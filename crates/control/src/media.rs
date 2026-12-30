//! What is playing on this PC, read from Windows itself (the same data as the volume flyout). No Spotify
//! account, Premium or API key is involved.

use crate::hub::Hub;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Weak};
use std::time::Duration;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::DataReader;

const MAX_ART: u64 = 6 * 1024 * 1024;

/// A cover, named by its content so pages can tell a new one from the old one.
pub struct Art {
    pub id: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

fn mime(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'B', b'M', ..] => Some("image/bmp"),
        _ => None,
    }
}

/// Spotify's own app (from its site or the Store), or Spotifast, a lighter player for the same account.
fn is_spotify(app: &str) -> bool {
    let app = app.to_lowercase();
    app.contains("spotify") || app.contains("spotifast")
}
fn app_of(s: &Session) -> String {
    s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default()
}
fn playing(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == Status::Playing)
}

/// Spotify only, or whatever plays, with Spotify first.
fn choose(manager: &Manager, any: bool) -> Option<Session> {
    let sessions: Vec<Session> = manager.GetSessions().ok()?.into_iter().collect();
    let (spotify, others): (Vec<_>, Vec<_>) = sessions.into_iter().partition(|s| is_spotify(&app_of(s)));
    if !any {
        return spotify.into_iter().next();
    }
    let mut all = spotify;
    all.extend(others);
    let first_playing = all.iter().position(playing).unwrap_or(0);
    (!all.is_empty()).then(|| all.swap_remove(first_playing))
}

/// Windows time (100 ns since 1601) to Unix milliseconds.
fn unix(ticks: i64) -> i64 {
    ticks / 10_000 - 11_644_473_600_000
}

/// Where the song is now. Players report a position now and then; while it plays the rest is the clock.
fn position(reported: i64, at: i64, now: i64, playing: bool, duration: i64) -> i64 {
    let moved = if playing && at > 0 { (now - at).max(0) } else { 0 };
    let p = reported + moved;
    if duration > 0 { p.clamp(0, duration) } else { p.max(0) }
}

fn read(s: &Session) -> windows::core::Result<Value> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = p.Title()?.to_string();
    let artist = [p.Artist()?.to_string(), p.AlbumArtist().map(|a| a.to_string()).unwrap_or_default()].into_iter().find(|a| !a.is_empty()).unwrap_or_default();
    let on = playing(s);
    let now = crate::now();
    let (at, duration) = s.GetTimelineProperties().and_then(|t| {
        let duration = (t.EndTime()?.Duration - t.StartTime()?.Duration) / 10_000;
        Ok((position(t.Position()?.Duration / 10_000, unix(t.LastUpdatedTime()?.UniversalTime), now, on, duration), duration.max(0)))
    }).unwrap_or((0, 0));
    let cut = |s: String| s.chars().filter(|c| !c.is_control()).take(200).collect::<String>();
    Ok(json!({
        "title": cut(title), "artist": cut(artist), "album": cut(p.AlbumTitle()?.to_string()), "playing": on,
        "position": at, "at": now, "duration": duration, "spotify": is_spotify(&app_of(s))
    }))
}

fn cover(s: &Session) -> windows::core::Result<Option<Art>> {
    let stream = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_ART {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    let got = reader.LoadAsync(size as u32)?.join()?;
    let mut bytes = vec![0; got as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(mime(&bytes).map(|mime| {
        let id = Sha256::digest(&bytes)[..8].iter().map(|b| format!("{b:02x}")).collect();
        Art { id, mime, bytes }
    }))
}

/// Something a viewer would notice: another song, play or pause, or a jump inside it.
pub fn differs(old: &Value, new: &Value) -> bool {
    if ["title", "artist", "album", "playing", "duration"].iter().any(|k| old[k] != new[k]) {
        return true;
    }
    let n = |v: &Value, k: &str| v[k].as_i64().unwrap_or(0);
    let expected = n(old, "position") + if old["playing"] == true { n(new, "at") - n(old, "at") } else { 0 };
    (expected - n(new, "position")).abs() > 2500
}

/// Runs on its own thread: these Windows calls block.
pub fn follow(hub: &Arc<Hub>) {
    let hub: Weak<Hub> = Arc::downgrade(hub);
    let _ = std::thread::Builder::new().name("media".into()).spawn(move || {
        let mut manager = None;
        let mut song = String::new();
        let mut looks = 0u32;
        while let Some(hub) = hub.upgrade() {
            if manager.is_none() {
                manager = Manager::RequestAsync().and_then(|r| r.join()).ok();
            }
            let session = manager.as_ref().and_then(|m| choose(m, hub.any_player()));
            // A player that just closed can fail for a moment; that is the same as nothing playing.
            let found = session.as_ref().and_then(|s| read(s).ok()).filter(|m| m["title"] != "");
            match (session, found) {
                (Some(s), Some(m)) => {
                    let name = format!("{}/{}/{}", m["title"], m["artist"], m["album"]);
                    if name != song {
                        song = name;
                        looks = 0;
                    }
                    // The cover often arrives a few seconds after the title, so look again for a while.
                    let art = if looks < 6 || looks.is_multiple_of(15) { cover(&s).ok() } else { None };
                    looks += 1;
                    hub.music(m, art.flatten());
                }
                _ => {
                    song.clear();
                    hub.music(Value::Null, None);
                }
            }
            drop(hub);
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_follows_the_clock_only_while_playing() {
        assert_eq!(position(10_000, 1_000, 4_000, true, 200_000), 13_000);
        assert_eq!(position(10_000, 1_000, 4_000, false, 200_000), 10_000);
        assert_eq!(position(10_000, 1_000, 900_000, true, 20_000), 20_000);
        assert_eq!(unix(116_444_736_000_000_000), 0);
    }

    #[test]
    fn only_changes_somebody_would_notice_are_sent() {
        let a = json!({"title":"x","playing":true,"position":1000,"at":0,"duration":9});
        let later = json!({"title":"x","playing":true,"position":6200,"at":5000,"duration":9});
        assert!(!differs(&a, &later));
        assert!(differs(&a, &json!({"title":"x","playing":true,"position":60000,"at":5000,"duration":9})));
        assert!(differs(&a, &json!({"title":"y","playing":true,"position":0,"at":5000,"duration":9})));
        assert!(differs(&Value::Null, &a));
        assert!(!differs(&Value::Null, &Value::Null));
    }

    #[test]
    fn spotify_and_spotifast_count_as_spotify() {
        for app in ["Spotify.exe", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "spotifast.exe"] {
            assert!(is_spotify(app), "{app}");
        }
        assert!(!is_spotify("Helium.L5L2GANXKXXQVKP2JP62VJ3FBU"));
    }

    #[test]
    fn covers_must_be_images() {
        assert_eq!(mime(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(mime(b"<svg onload=alert(1)>"), None);
    }
}
