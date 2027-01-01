use super::*;
use kosmik_core::fake_obs::{FakeObs, item};
use kosmik_core::obs::ObsSettings;
use parts::Status;
use std::time::{Duration, Instant};

struct Bench {
    suite: Arc<Suite>,
    http: reqwest::Client,
    tmp: tempfile::TempDir,
}

fn put(file: PathBuf, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

/// The four old programs' folders, as they really look.
fn old_folders(at: &Path) {
    put(at.join("Kosmik Voice/config.json"), &json!({ "version": 1, "discord": { "clientId": "123456789012345678" }, "users": [], "presets": [{ "id": "main", "name": "Main", "mode": "reactive", "theme": "clean", "users": [] }] }).to_string());
    put(at.join("Kosmik Voice/secrets.json"), r#"{ "clientSecret": "top-secret", "refreshToken": "token-secret" }"#);
    put(at.join("Kosmik Voice/assets/me-idle.png"), "picture");
    put(at.join("Kosmik Voice/hotkeys.json"), r#"{ "hide": "Alt+F9" }"#);
    put(at.join("Kosmik Voice/kosmik-voice.log"), "log");
    put(at.join("Kosmik Voice/app-first-run.done"), "");
    put(at.join("Kosmik Layouts/profiles.json"), &json!({ "scene": "Live", "profiles": [{ "id": "lol", "name": "League", "processes": ["league of legends.exe"], "items": {} }] }).to_string());
    put(at.join("Kosmik Layouts/hotkeys.json"), r#"{ "lock": "", "next": "Ctrl+Alt+Shift+N", "layout:lol": "Ctrl+F5" }"#);
    put(at.join("Kosmik Layouts/obs-connection.json"), r#"{ "mode": "manual", "host": "192.168.1.20", "port": 4460, "password": "obs-secret" }"#);
    let app = |id: &str, path: &str| json!({ "id": id, "name": id, "path": path, "args": [] });
    put(at.join("Kosmik Stagehand/config.json"), &json!({
        "apps": [app("bot", r"C:\bot\Streamer.bot.exe"), app("voice", r"C:\Users\me\AppData\Local\Kosmik Voice\kosmik-voice.exe"), app("layouts", r"D:\x\KOSMIK-LAYOUTS.EXE")],
        "profiles": [{ "id": "stream", "name": "Stream", "apps": ["bot", "voice", "layouts"] }],
        "active_profile": "stream", "hooks_token": "0123456789abcdef0123456789abcdef",
    }).to_string());
    put(at.join("Kosmik Control/control.json"), &json!({ "presets": { "lol": { "name": "League", "title": "¡Hola!" } } }).to_string());
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() { all.extend(snapshot(&p)) } else { all.push((p.clone(), std::fs::read(&p).unwrap())) }
    }
    all.sort();
    all
}

async fn bench(settings: Value, old: bool, obs: Option<(String, String)>, ports: Ports) -> Bench {
    let tmp = tempfile::tempdir().unwrap();
    let (data_dir, folder) = (tmp.path().join("suite"), tmp.path().join("old"));
    std::fs::create_dir_all(&folder).unwrap();
    if old {
        old_folders(&folder);
    }
    put(data_dir.join("suite.json"), &settings.to_string());
    let read = obs.clone().map(|(url, password)| ObsSettings { enabled: true, port: 1, auth_required: true, url, password });
    let suite = Suite::start(Options {
        port: 0,
        ports,
        credential: format!("Kosmik Suite test {}", data_dir.display()),
        data_dir,
        public_dir: None,
        // Nobody listens there: never this PC's own Discord or Streamer.bot.
        pipe_paths: vec![r"\\.\pipe\kosmik-suite-test-none".into()],
        bot_url: Some("ws://127.0.0.1:1".into()),
        discord_url: Some("http://127.0.0.1:1".into()),
        obs_url: obs.is_none().then(|| "ws://127.0.0.1:1".into()),
        obs_password: None,
        read_obs: Arc::new(move || read.clone()),
        old: Old { folder, live: false },
    }).await.unwrap();
    Bench { suite, http: reqwest::Client::new(), tmp }
}

impl Bench {
    async fn ask(&self, method: &str, path: &str, body: Value) -> (u16, Value) {
        let r = self.http.request(method.parse().unwrap(), format!("{}{path}", self.suite.url)).header("Origin", &self.suite.url).json(&body).send().await.unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }

    async fn until(&self, part: &str, what: impl Fn(&Status) -> bool) -> Status {
        let end = Instant::now() + Duration::from_secs(40);
        loop {
            let s = self.suite.parts.status(part);
            if what(&s) {
                return s;
            }
            assert!(Instant::now() < end, "{part} is still {s:?}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn on(&self, part: &str) -> String {
        match self.until(part, |s| matches!(s, Status::On { .. })).await {
            Status::On { url } => url,
            _ => unreachable!(),
        }
    }

    async fn get(&self, url: String) -> Value {
        self.http.get(url).send().await.unwrap().json().await.unwrap()
    }
}

const FREE: Ports = Ports { voice: 0, layouts: 0, stagehand: 0, control: 0 };

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn moving_in_brings_everything_and_leaves_the_old_folders_alone() {
    let fake = FakeObs::start("pw", vec![("Live", vec![item(1, "Camera", 0.0, 0.0)])]).await;
    let b = bench(json!({}), true, Some((fake.url.clone(), "pw".into())), FREE).await;
    let old = b.tmp.path().join("old");
    let before = snapshot(&old);

    let s = b.suite.state();
    assert_eq!((s["ready"].clone(), s["parts"][0]["state"].clone()), (json!(false), json!("off")), "nothing starts before the choice");
    assert_eq!(s["old"], json!([
        { "id": "voice", "name": "Kosmik Voice", "count": 1 }, { "id": "layouts", "name": "Kosmik Layouts", "count": 1 },
        { "id": "control", "name": "Kosmik Control", "count": 1 }, { "id": "stagehand", "name": "Kosmik Stagehand", "count": 1 },
    ]), "the Kosmik programs in Stagehand's list don't count");

    // OBS answers, and says a recording is on: not now.
    fake.st().outputs = json!([{ "outputName": "rec", "outputKind": "ffmpeg_muxer", "outputActive": true }]);
    assert_eq!(b.ask("POST", "/api/move", json!({ "import": true })).await, (409, json!({ "error": "live" })));
    assert_eq!(b.suite.settings()["ready"], false);
    fake.st().outputs = json!([{ "outputName": "replay", "outputKind": "replay_buffer", "outputActive": true }]);
    let (status, _) = b.ask("POST", "/api/move", json!({ "import": true })).await;
    assert_eq!(status, 200);
    assert_eq!(snapshot(&old), before, "copied, not moved");

    let (voice, layouts, programs, control) = (b.on("voice").await, b.on("layouts").await, b.on("stagehand").await, b.on("control").await);
    assert_eq!(b.get(format!("{voice}/api/discord")).await["clientId"], "123456789012345678");
    assert_eq!(b.http.get(format!("{voice}/assets/me-idle.png")).send().await.unwrap().text().await.unwrap(), "picture");
    assert_eq!(b.get(format!("{layouts}/api/state")).await["profiles"][0]["name"], "League");
    let p = b.get(format!("{programs}/api/state")).await;
    assert_eq!(p["config"]["apps"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect::<Vec<_>>(), ["bot"], "the suite replaces the others");
    assert_eq!(p["config"]["profiles"][0]["apps"], json!(["bot"]));
    assert!(b.get(format!("{programs}/api/hooks")).await["base"].as_str().unwrap().ends_with("/hook/0123456789abcdef0123456789abcdef/"), "Stream Deck keys keep working");
    assert_eq!(b.get(format!("{control}/api/health")).await["app"], "kosmik-control");
    assert!(std::fs::read_to_string(b.suite.dir.join("control/control.json")).unwrap().contains("¡Hola!"));
    for gone in ["voice/kosmik-voice.log", "voice/app-first-run.done", "voice/hotkeys.json", "layouts/obs-connection.json", "moving"] {
        assert!(!b.suite.dir.join(gone).exists(), "{gone}");
    }

    // One hotkeys file, one OBS connection.
    let hk = &b.suite.hotkeys;
    assert_eq!((hk.key("voice.hide"), hk.key("layouts.lock"), hk.key("layouts.layout:lol")), ("Alt+F9".into(), String::new(), "Ctrl+F5".into()));
    assert_eq!(hk.key("stagehand.start_everything"), "Ctrl+Alt+Shift+S", "no saved keys: the default");
    let s = b.suite.state();
    assert_eq!((s["obsInfo"]["url"].clone(), s["obsInfo"]["hasPassword"].clone()), (json!("ws://192.168.1.20:4460"), json!(true)));
    let all = s.to_string();
    assert!(!all.contains("secret") && !all.contains("0123456789abcdef"), "{all}");

    // Again later: what is here now is kept.
    put(b.suite.dir.join("voice/assets/new.png"), "new");
    b.suite.move_in(true, false, true).await.unwrap();
    b.on("voice").await;
    assert!(!b.suite.dir.join("voice/assets/new.png").exists());
    let backup = std::fs::read_dir(&b.suite.dir).unwrap().map(|e| e.unwrap().path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("backup-")).unwrap();
    assert_eq!(std::fs::read_to_string(backup.join("voice/assets/new.png")).unwrap(), "new");
    b.suite.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_part_fails_and_comes_back_without_touching_the_others() {
    let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = holder.local_addr().unwrap().port();
    let b = bench(json!({ "ready": true, "parts": { "stagehand": false } }), false, None, Ports { layouts: port, ..FREE }).await;
    let (voice, control) = (b.on("voice").await, b.on("control").await);
    assert_eq!(b.until("layouts", |s| matches!(s, Status::Failed { .. })).await, Status::Failed { code: "port_busy", detail: port.to_string() });
    assert_eq!(b.suite.parts.status("stagehand"), Status::Off);
    let registered = |id: &str| b.suite.hotkeys.to_register().iter().any(|(a, _)| a == id);
    assert!(!registered("control.moment"), "no key until somebody picks one");
    b.suite.hotkeys.set("control.moment", "Ctrl+Alt+M").unwrap();
    assert!(registered("control.moment"));
    assert!(registered("voice.hide") && !registered("layouts.lock") && !registered("stagehand.start_everything"));
    assert_eq!(b.ask("POST", "/api/part", json!({ "id": "layouts", "do": "takeover" })).await, (409, json!({ "error": "not_ours" })));

    // The port gets free: it starts by itself.
    drop(holder);
    assert_eq!(b.on("layouts").await, format!("http://127.0.0.1:{port}"));
    assert!(registered("layouts.lock"));

    // One stops answering: it is started again, the others keep running.
    b.suite.parts.break_down("voice");
    b.until("voice", |s| matches!(s, Status::On { url } if *url != voice)).await;
    assert_eq!(b.get(format!("{control}/api/health")).await["app"], "kosmik-control");
    assert_eq!(b.on("control").await, control);

    // Off and on again from the settings, remembered.
    let (_, s) = b.ask("PUT", "/api/settings", json!({ "parts": { "voice": false }, "look": "pixel" })).await;
    assert_eq!((s["parts"][2]["id"].clone(), s["parts"][2]["on"].clone(), s["look"].clone()), (json!("voice"), json!(false), json!("pixel")));
    b.until("voice", |s| *s == Status::Off).await;
    assert!(!registered("voice.hide") && b.suite.parts.handles().voice.is_none());
    assert_eq!(load_settings(&b.suite.dir)["parts"]["voice"], false);
    b.suite.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_window_may_change_things() {
    let fake = FakeObs::start("pw", vec![("Live", vec![item(1, "Camera", 0.0, 0.0)])]).await;
    let b = bench(json!({}), false, Some((fake.url.clone(), "pw".into())), FREE).await;
    let url = format!("{}/api/settings", b.suite.url);
    let send = |origin: Option<&str>, host: Option<&str>| {
        let mut r = b.http.put(&url).json(&json!({ "look": "pixel" }));
        if let Some(o) = origin { r = r.header("Origin", o) }
        if let Some(h) = host { r = r.header("Host", h) }
        r.send()
    };
    assert_eq!(send(None, None).await.unwrap().status(), 403);
    assert_eq!(send(Some("https://evil.example"), None).await.unwrap().status(), 403);
    assert_eq!(send(Some("http://evil.example"), Some("evil.example")).await.unwrap().status(), 403);
    assert_eq!(send(Some(&b.suite.url), None).await.unwrap().status(), 200);
    assert_eq!(b.ask("PUT", "/api/settings", json!({ "parts": { "nope": true } })).await.0, 400);
    assert_eq!(b.ask("PUT", "/api/hotkeys", json!({ "id": "voice.hide", "key": "Ctrl+Alt+Shift+L" })).await, (400, json!({ "error": "in_use_here" })), "another part has it");
    assert_eq!(b.ask("PUT", "/api/obs", json!({ "mode": "manual", "host": "a b", "port": 1 })).await.1["fields"][0]["field"], "host");
    let page = b.http.get(&b.suite.url).send().await.unwrap();
    assert!(page.headers()["content-security-policy"].to_str().unwrap().contains("frame-ancestors 'none'"));

    // Nothing to bring in: start empty. A page of a part may be shown in the window only.
    assert_eq!(b.ask("POST", "/api/move", json!({ "import": true, "sure": true })).await, (409, json!({ "error": "nothing_found" })));
    assert_eq!(b.ask("POST", "/api/move", json!({ "import": false })).await.0, 200);
    for (part, path) in [("control", "/"), ("layouts", "/"), ("voice", "/editor/"), ("stagehand", "/")] {
        let r = b.http.get(format!("{}{path}", b.on(part).await)).send().await.unwrap();
        let csp = r.headers()["content-security-policy"].to_str().unwrap().to_string();
        assert!(r.status().is_success() && csp.split("frame-ancestors ").nth(1).is_some_and(|a| a.contains("http://127.0.0.1:")) && !csp.contains('*'), "{part}: {csp}");
    }
    b.suite.stop().await;
}
