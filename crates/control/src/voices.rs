//! Turns text into sound and plays it: a speech server (the same requests as OpenAI's, which local ones
//! answer too) or the voices installed in Windows.

use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// Every voice is brought to this: 24 kHz, 16 bits, one channel. Two bytes per sample.
pub const RATE: u32 = 24_000;
const SECOND: usize = RATE as usize * 2;
/// A voice that has to be loaded first takes its time. Once it talks, a gap this long means it died.
const FIRST_SOUND: Duration = Duration::from_secs(75);
const NEXT_SOUND: Duration = Duration::from_secs(20);
/// Five minutes of sound. Nothing read from a chat is longer.
const LONGEST: usize = SECOND * 300;

/// One spoken line while it is being made and played.
#[derive(Default)]
pub struct Clip {
    state: Mutex<State>,
    changed: Notify,
}
#[derive(Default)]
struct State {
    pcm: Vec<u8>,
    first: Option<Instant>,
    done: bool,
    failed: Option<String>,
    cancelled: bool,
    /// Somebody is playing it, and has finished.
    taken: bool,
    played: bool,
}

impl Clip {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn change<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let r = f(&mut self.lock());
        self.changed.notify_waiters();
        r
    }
    /// Waits for `look` to find something. It is asked again after every change.
    pub async fn until<T>(&self, mut look: impl FnMut(&Clip) -> Option<T>) -> T {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if let Some(found) = look(self) {
                return found;
            }
            changed.await;
        }
    }

    pub fn push(&self, bytes: &[u8]) -> bool {
        self.change(|s| {
            s.first.get_or_insert_with(Instant::now);
            s.pcm.extend_from_slice(bytes);
            !s.cancelled && s.pcm.len() < LONGEST
        })
    }
    pub fn finish(&self, result: Result<(), String>) {
        self.change(|s| {
            s.done = true;
            if s.pcm.len() < 2 {
                s.failed = Some(result.err().unwrap_or_else(|| "no sound came back".into()));
            }
        });
    }
    pub fn cancel(&self) {
        self.change(|s| s.cancelled = true);
    }
    pub fn cancelled(&self) -> bool {
        self.lock().cancelled
    }
    pub fn failed(&self) -> Option<String> {
        self.lock().failed.clone()
    }
    /// Only the first one to ask plays it.
    pub fn take(&self) -> bool {
        self.change(|s| !s.cancelled && !std::mem::replace(&mut s.taken, true))
    }
    pub fn taken(&self) -> bool {
        self.lock().taken
    }
    pub fn played(&self) {
        self.change(|s| s.played = true);
    }
    pub fn over(&self) -> bool {
        let s = self.lock();
        s.played || s.cancelled
    }
    /// How long it lasts, once all of it is there.
    pub fn length(&self) -> Option<Duration> {
        let s = self.lock();
        s.done.then(|| Duration::from_secs_f64(s.pcm.len() as f64 / SECOND as f64))
    }
    /// Enough to start without stopping halfway: all of it, or a little when it comes in faster than it is spoken.
    pub fn ready(&self) -> bool {
        let s = self.lock();
        let have = s.pcm.len() as f64 / SECOND as f64;
        s.done || s.cancelled || have >= 0.4 && s.first.is_some_and(|t| have - 0.2 > t.elapsed().as_secs_f64() * 1.2)
    }
    /// What there is from `at` on, and whether that was the end.
    pub fn read(&self, at: usize) -> (Vec<u8>, bool) {
        let s = self.lock();
        let end = s.pcm.len() & !1;
        (s.pcm[at.min(end)..end].to_vec(), s.done || s.cancelled)
    }
}

#[derive(Clone)]
pub struct Order {
    /// "server:Name" or "pc:Name". "pc:" alone is the one Windows uses by default.
    pub voice: String,
    pub text: String,
    /// Per cent. 100 leaves a server voice at the speed saved with it.
    pub speed: i64,
    pub server: String,
}

/// Starts making it and returns at once.
pub fn make(order: Order) -> Arc<Clip> {
    let clip = Arc::new(Clip::default());
    let c = clip.clone();
    tokio::spawn(async move {
        let result = match order.voice.split_once(':') {
            Some(("server", name)) => tokio::select! {
                r = ask(&order, name, &c) => r,
                // Hanging up frees the server for the next line.
                _ = c.until(|c| c.cancelled().then_some(())) => Ok(()),
            },
            Some(("pc", name)) => {
                let (name, o, c) = (name.to_string(), order.clone(), c.clone());
                tokio::task::spawn_blocking(move || windows_voices::speak(&name, &o.text, o.speed, &c)).await.unwrap_or_else(|e| Err(e.to_string()))
            }
            _ => Err("no voice chosen".into()),
        };
        c.finish(result);
    });
    clip
}

fn client() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(4)).build().expect("http client")
}

async fn ask(order: &Order, voice: &str, clip: &Clip) -> Result<(), String> {
    if order.server.is_empty() {
        return Err("no voice server set".into());
    }
    let mut body = json!({ "model": "tts-1", "voice": voice, "input": order.text, "response_format": "pcm", "stream": true });
    if order.speed != 100 {
        body["speed"] = json!(order.speed as f64 / 100.0);
    }
    let slow = |_| "the voice server took too long".to_string();
    let plain = |e: reqwest::Error| e.without_url().to_string();
    let sent = client().post(format!("{}/v1/audio/speech", order.server)).json(&body).send();
    let mut answer = tokio::time::timeout(FIRST_SOUND, sent).await.map_err(slow)?.map_err(plain)?;
    if !answer.status().is_success() {
        return Err(format!("the voice server answered {}", answer.status().as_u16()));
    }
    let mut wait = FIRST_SOUND;
    let mut first = true;
    while let Some(bytes) = tokio::time::timeout(wait, answer.chunk()).await.map_err(slow)?.map_err(plain)? {
        // Some answer with a WAV anyway: its header would be a click.
        let skip = if std::mem::take(&mut first) && bytes.starts_with(b"RIFF") { 44.min(bytes.len()) } else { 0 };
        if !clip.push(&bytes[skip..]) {
            return Ok(());
        }
        wait = NEXT_SOUND;
    }
    Ok(())
}

/// The names in any of the lists a server may answer with.
fn names(v: &Value) -> Vec<String> {
    let mut all = vec![];
    for list in ["presets", "voices", "kokoro", "data"] {
        for n in v[list].as_array().into_iter().flatten() {
            if let Some(n) = [n, &n["name"], &n["id"], &n["voice_id"]].into_iter().find_map(Value::as_str) {
                all.push(n.to_string());
            }
        }
    }
    all
}

/// Voices of the server, or why there are none.
pub async fn on_server(server: &str) -> Result<Vec<String>, String> {
    let mut why = String::new();
    for path in ["/v1/voices", "/v1/audio/voices"] {
        let got = async {
            let r = client().get(format!("{server}{path}")).timeout(Duration::from_secs(8)).send().await.map_err(|e| e.without_url().to_string())?;
            if r.status().is_success() { r.json::<Value>().await.map_err(|e| e.without_url().to_string()) } else { Err(format!("the voice server answered {}", r.status().as_u16())) }
        }.await;
        match got.map(|v| names(&v)) {
            Ok(list) if !list.is_empty() => return Ok(list),
            Ok(_) => why = "the voice server has no voices".into(),
            Err(e) => why = e,
        }
    }
    Err(why)
}

pub async fn on_pc() -> Vec<String> {
    tokio::task::spawn_blocking(windows_voices::list).await.unwrap_or_default()
}

// ---------- playing on this PC ----------

/// Between the sound as it is made and what the sound card wants.
struct Feed {
    clip: Arc<Clip>,
    have: VecDeque<f32>,
    at: usize,
    /// Position in `have`, and how far each output frame moves.
    pos: f64,
    step: f64,
    volume: f32,
}
/// Samples looked at on each side to work out the ones in between. Fewer makes a voice dull and gritty.
const SIDE: usize = 12;
impl Feed {
    fn new(clip: Arc<Clip>, rate: u32, volume: f32) -> Feed {
        Feed { clip, have: VecDeque::new(), at: 0, pos: 0.0, step: RATE as f64 / rate as f64, volume }
    }
    /// One value for every channel. Silence while more is on its way, None after the end.
    fn next(&mut self) -> Option<f32> {
        let i = self.pos as usize;
        if self.have.len() <= i + SIDE {
            let (bytes, end) = self.clip.read(self.at);
            self.at += bytes.len();
            self.have.extend(bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0));
            if self.have.len() <= if end { i } else { i + SIDE } {
                return if end { None } else { Some(0.0) };
            }
        }
        let v = self.between();
        self.pos += self.step;
        // What was just heard stays a little: it is needed for the next ones.
        let old = (self.pos as usize).saturating_sub(SIDE).min(self.have.len());
        self.have.drain(..old);
        self.pos -= old as f64;
        Some(v * self.volume)
    }
    /// The value at `pos`, from the samples around it (a windowed sinc).
    fn between(&self) -> f32 {
        let i = self.pos as isize;
        let (part, last, wide) = (self.pos.fract(), self.have.len() as isize - 1, (1.0 / self.step).min(1.0));
        let (mut sum, mut all) = (0.0, 0.0);
        for k in 1 - SIDE as isize..=SIDE as isize {
            let d = k as f64 - part;
            let x = std::f64::consts::PI * d;
            let sinc = if d.abs() < 1e-9 { wide } else { (x * wide).sin() / x };
            let weight = sinc * (0.5 + 0.5 * (x / (SIDE as f64 + 1.0)).cos());
            sum += weight * self.have[(i + k).clamp(0, last) as usize] as f64;
            all += weight;
        }
        (sum / all) as f32
    }
}

pub fn devices() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let mut all: Vec<String> = cpal::default_host().output_devices().into_iter().flatten().filter_map(|d| Some(d.description().ok()?.name().to_string())).collect();
    all.sort();
    all.dedup();
    all
}

/// Plays it to the end. Blocks.
pub fn play(clip: &Arc<Clip>, device: &str, volume: i64) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let why = |e: cpal::Error| e.to_string();
    let host = cpal::default_host();
    let named = || host.output_devices().ok()?.find(|d| d.description().is_ok_and(|n| n.name() == device));
    let chosen = if device.is_empty() { None } else { named() };
    if chosen.is_none() && !device.is_empty() {
        crate::log::line("[speech] the chosen sound output isn't there; using the usual one".to_string());
    }
    let out = chosen.or_else(|| host.default_output_device()).ok_or("this PC has no sound output")?;
    let config = out.default_output_config().map_err(why)?;
    let (channels, format) = (config.channels().max(1) as usize, config.sample_format());
    let mut feed = Feed::new(clip.clone(), config.sample_rate(), volume as f32 / 100.0);
    let (end, ended) = std::sync::mpsc::channel::<Option<String>>();
    let broke = end.clone();
    let failed = move |e: cpal::Error| {
        if !matches!(e.kind(), cpal::ErrorKind::DeviceChanged | cpal::ErrorKind::Xrun | cpal::ErrorKind::RealtimeDenied) {
            let _ = broke.send(Some(e.to_string()));
        }
    };
    // Some outputs swallow the first moment after they wake up.
    let mut quiet = config.sample_rate() as usize * 3 / 20;
    let mut fill = move |frames: usize, put: &mut dyn FnMut(usize, f32)| {
        for i in 0..frames {
            if quiet > 0 {
                quiet -= 1;
                put(i, 0.0);
                continue;
            }
            put(i, match feed.next() {
                Some(v) => v,
                None => { let _ = end.send(None); 0.0 }
            });
        }
    };
    let wait = Some(Duration::from_secs(5));
    let stream = match format {
        cpal::SampleFormat::F32 => out.build_output_stream(config.into(), move |d: &mut [f32], _: &_| fill(d.len() / channels, &mut |i, v| d[i * channels..(i + 1) * channels].fill(v)), failed, wait),
        cpal::SampleFormat::I16 => out.build_output_stream(config.into(), move |d: &mut [i16], _: &_| fill(d.len() / channels, &mut |i, v| d[i * channels..(i + 1) * channels].fill((v * 32767.0) as i16)), failed, wait),
        cpal::SampleFormat::I32 => out.build_output_stream(config.into(), move |d: &mut [i32], _: &_| fill(d.len() / channels, &mut |i, v| d[i * channels..(i + 1) * channels].fill((v as f64 * 2147483647.0) as i32)), failed, wait),
        other => return Err(format!("this sound output wants {other}")),
    }.map_err(why)?;
    stream.play().map_err(why)?;
    loop {
        match ended.recv_timeout(Duration::from_millis(50)) {
            Ok(Some(e)) => return Err(e),
            // The last piece is still on its way to the speakers.
            Ok(None) => { std::thread::sleep(Duration::from_millis(300)); return Ok(()) }
            Err(_) if clip.cancelled() => return Ok(()),
            Err(_) => {}
        }
    }
}

// ---------- the voices of Windows ----------

#[cfg(windows)]
mod windows_voices {
    use super::{Clip, RATE};
    use std::time::Duration;
    use windows::Win32::Media::Audio::WAVEFORMATEX;
    use windows::Win32::Media::Speech::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::SHCreateMemStream;
    use windows::core::{GUID, PCWSTR, PWSTR, Result, w};

    const WAVE: GUID = GUID::from_u128(0xC31ADBAE_527F_4FF5_A230_F62BB61FF70C);
    /// The classic ones, where extra voices register too, and the ones Windows added later.
    const PLACES: [PCWSTR; 2] = [SPCAT_VOICES, w!("HKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Speech_OneCore\\Voices")];

    /// Windows' speech needs this on each thread that uses it.
    struct Com;
    impl Com {
        fn start() -> Com {
            unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
            Com
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    fn text(p: PWSTR) -> String {
        unsafe {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
    }
    fn tokens() -> Vec<(String, ISpObjectToken)> {
        let mut all: Vec<(String, ISpObjectToken)> = vec![];
        for place in PLACES {
            let found = || -> Result<IEnumSpObjectTokens> {
                unsafe {
                    let c: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
                    c.SetId(place, false)?;
                    c.EnumTokens(PCWSTR::null(), PCWSTR::null())
                }
            };
            let Ok(list) = found() else { continue };
            loop {
                let mut one = None;
                if unsafe { list.Next(1, &mut one, None) }.is_err() {
                    break;
                }
                let Some(token) = one else { break };
                unsafe {
                    // Made for .NET programs only: Windows lists it but can't start it from here.
                    if token.GetStringValue(w!("Assembly")).map(text).is_ok() {
                        continue;
                    }
                    let Ok(name) = token.GetStringValue(PCWSTR::null()).map(text) else { continue };
                    // "Microsoft Zira Desktop - English (United States)"
                    let name = name.split(" - ").next().unwrap_or("").trim().to_string();
                    if !name.is_empty() && !all.iter().any(|(n, _)| *n == name) {
                        all.push((name, token));
                    }
                }
            }
        }
        all
    }
    pub fn list() -> Vec<String> {
        let _com = Com::start();
        tokens().into_iter().map(|(n, _)| n).collect()
    }

    pub fn speak(name: &str, words: &str, speed: i64, clip: &Clip) -> std::result::Result<(), String> {
        let _com = Com::start();
        let token = if name.is_empty() { None } else {
            Some(tokens().into_iter().find(|(n, _)| n == name).ok_or_else(|| format!("Windows has no voice \"{name}\""))?.1)
        };
        say(token, words, speed, clip).map_err(|e| e.message())
    }

    fn say(token: Option<ISpObjectToken>, words: &str, speed: i64, clip: &Clip) -> Result<()> {
        let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let wide: Vec<u16> = words.encode_utf16().chain([0]).collect();
        unsafe {
            let voice: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL)?;
            if let Some(t) = &token {
                voice.SetVoice(t)?;
            }
            // 10 is three times as fast, -10 a third.
            voice.SetRate(((speed as f64 / 100.0).ln() / 3f64.ln() * 10.0).round().clamp(-10.0, 10.0) as i32)?;
            let memory = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_thread)?;
            let out: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
            out.SetBaseStream(&memory, &WAVE, &format)?;
            voice.SetOutput(&out, false)?;
            voice.Speak(PCWSTR(wide.as_ptr()), (SPF_ASYNC.0 | SPF_IS_NOT_XML.0) as u32, None)?;
            let done = voice.SpeakCompleteEvent();
            while windows_sys::Win32::System::Threading::WaitForSingleObject(done.0 as _, Duration::from_millis(40).as_millis() as u32) != 0 {
                if clip.cancelled() {
                    return voice.Speak(PCWSTR::null(), SPF_PURGEBEFORESPEAK.0 as u32, None);
                }
            }
            memory.Seek(0, STREAM_SEEK_SET, None)?;
            let mut piece = vec![0u8; 64 * 1024];
            loop {
                let mut got = 0u32;
                memory.Read(piece.as_mut_ptr() as *mut _, piece.len() as u32, Some(&mut got)).ok()?;
                if got == 0 || !clip.push(&piece[..got as usize]) {
                    return Ok(());
                }
            }
        }
    }
}
#[cfg(not(windows))]
mod windows_voices {
    pub fn list() -> Vec<String> {
        vec![]
    }
    pub fn speak(_: &str, _: &str, _: i64, _: &super::Clip) -> Result<(), String> {
        Err("these voices only exist on Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(samples: &[i16]) -> Arc<Clip> {
        let c = Arc::new(Clip::default());
        c.push(&samples.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>());
        c
    }

    #[test]
    fn sound_keeps_its_length_and_volume_at_another_rate() {
        let c = clip(&[16384; 2400]);
        c.finish(Ok(()));
        let mut f = Feed::new(c, 48_000, 0.5);
        let out: Vec<f32> = std::iter::from_fn(|| f.next()).collect();
        assert!((out.len() as i64 - 4800).abs() <= 4, "{}", out.len());
        assert!(out.iter().all(|v| (v - 0.25).abs() < 0.001));
    }

    #[test]
    fn a_high_sound_stays_clean_at_another_rate() {
        let tone = |i: usize, rate: f64| (i as f64 * std::f64::consts::TAU * 7000.0 / rate).sin();
        let c = clip(&(0..4800).map(|i| (tone(i, 24_000.0) * 16384.0) as i16).collect::<Vec<_>>());
        c.finish(Ok(()));
        let mut f = Feed::new(c, 48_000, 1.0);
        let out: Vec<f32> = std::iter::from_fn(|| f.next()).collect();
        let off = (200..9000).map(|i| (out[i] as f64 - tone(i, 48_000.0) * 0.5).abs()).fold(0.0, f64::max);
        assert!(off < 0.005, "{off}");
    }

    #[test]
    fn a_gap_is_silence_and_only_the_end_ends_it() {
        let c = clip(&[1000; 30]);
        let mut f = Feed::new(c.clone(), RATE, 1.0);
        let first: Vec<f32> = (0..40).map(|_| f.next().unwrap()).collect();
        assert!(first[5] > 0.0 && first[35] == 0.0);
        c.push(&2000i16.to_le_bytes().repeat(20));
        assert!(f.next().unwrap() > 0.0, "goes on where it was");
        c.finish(Ok(()));
        assert!((0..60).map(|_| f.next()).any(|v| v.is_none()));
    }

    #[test]
    fn it_starts_early_only_when_sound_comes_fast_enough() {
        let c = clip(&vec![0; RATE as usize / 4]);
        assert!(!c.ready(), "a quarter of a second isn't enough");
        c.push(&vec![0; SECOND]);
        assert!(c.ready(), "more than a second at once");
        c.lock().first = Some(Instant::now() - Duration::from_secs(3));
        assert!(!c.ready(), "slower than it is spoken: wait for all of it");
        c.finish(Ok(()));
        assert!(c.ready() && c.length() == Some(Duration::from_millis(1250)));
        assert!(c.take() && !c.take(), "one plays it");
        let empty = Clip::default();
        empty.finish(Ok(()));
        assert!(empty.failed().is_some(), "no sound is a failure");
    }

    #[test]
    fn reads_the_voice_lists_servers_answer_with() {
        assert_eq!(names(&json!({ "presets": [{ "id": "1", "name": "Mora Suave" }], "kokoro": ["ef_dora"] })), ["Mora Suave", "ef_dora"]);
        assert_eq!(names(&json!({ "voices": ["a", { "id": "b" }] })), ["a", "b"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_windows_voice_makes_sound() {
        // A PC without voices (a build server may have none) has nothing to check.
        let Some(name) = windows_voices::list().into_iter().next() else { return };
        let c = Clip::default();
        c.finish(windows_voices::speak(&name, "Hello, <b>one</b> two.", 100, &c));
        assert_eq!(c.failed(), None, "{name}");
        assert!(c.length().unwrap() > Duration::from_millis(400));
        assert!(windows_voices::speak("Nobody", "x", 100, &c).is_err());
    }
}
