//! "Add to OBS": puts overlays in a scene, over the suite's one connection to OBS.

use crate::hub::{Hub, Seen};
use crate::store::{PLATFORMS, SCREENS, kind_of};
use kosmik_core::link::ObsLink;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

type Fail = (u16, &'static str);
const FAILED: Fail = (502, "obs_failed");

fn fail(e: kosmik_core::link::LinkError) -> Fail {
    (if e.code == "obs_failed" { 502 } else { 409 }, e.code)
}

struct Session(Arc<ObsLink>);

impl Session {
    async fn open(obs: &Arc<ObsLink>) -> Result<Session, Fail> {
        obs.ready().await.map_err(fail)?;
        Ok(Session(obs.clone()))
    }

    async fn call(&self, request: &str, data: Value) -> Result<Value, Fail> {
        self.0.call(request, data).await.map_err(|e| {
            if e.code == "obs_failed" {
                crate::log::line(format!("[obs] {}", e.message));
            }
            fail(e)
        })
    }

    /// Overlays of this app that are browser sources in OBS, whatever they were renamed to.
    async fn ours(&self, port: u16) -> Result<Vec<Source>, Fail> {
        let mut found = vec![];
        for name in names(&self.call("GetInputList", json!({ "inputKind": "browser_source" })).await?["inputs"], "inputName") {
            let settings = self.call("GetInputSettings", json!({ "inputName": name })).await?["inputSettings"].take();
            if settings["is_local_file"] == true {
                continue;
            }
            if let Some(key) = key_of(settings["url"].as_str().unwrap_or(""), port) {
                // OBS leaves out what is still at its default.
                let size = [settings["width"].as_u64().unwrap_or(800), settings["height"].as_u64().unwrap_or(600)];
                found.push(Source { name, key, size });
            }
        }
        Ok(found)
    }
    /// Names of the sources in a scene, also inside its groups.
    async fn inside(&self, scene: &str) -> Result<Vec<String>, Fail> {
        let items = self.call("GetSceneItemList", json!({ "sceneName": scene })).await?["sceneItems"].take();
        let mut all = names(&items, "sourceName");
        for group in items.as_array().into_iter().flatten().filter(|i| i["isGroup"] == true) {
            all.extend(names(&self.call("GetGroupSceneItemList", json!({ "sceneName": group["sourceName"] })).await?["sceneItems"], "sourceName"));
        }
        Ok(all)
    }
    async fn canvas(&self) -> Result<(f64, f64), Fail> {
        let video = self.call("GetVideoSettings", json!({})).await?;
        Ok((video["baseWidth"].as_f64().unwrap_or(1920.0), video["baseHeight"].as_f64().unwrap_or(1080.0)))
    }
    /// Everywhere these sources are, with the scene or group they are in.
    async fn items(&self, sources: &[&Source]) -> Result<Vec<(String, Value)>, Fail> {
        let mut found = vec![];
        let mut places: Vec<(String, bool)> = names(&self.call("GetSceneList", json!({})).await?["scenes"], "sceneName").into_iter().map(|n| (n, false)).collect();
        let mut at = 0;
        while let Some((place, group)) = places.get(at).cloned() {
            at += 1;
            let list = self.call(if group { "GetGroupSceneItemList" } else { "GetSceneItemList" }, json!({ "sceneName": place })).await?["sceneItems"].take();
            for i in list.as_array().into_iter().flatten() {
                let name = i["sourceName"].as_str().unwrap_or("");
                if i["isGroup"] == true && !places.iter().any(|p| p.0 == name) {
                    places.push((name.into(), true));
                }
                if sources.iter().any(|x| x.name == name) {
                    found.push((place.clone(), i.clone()));
                }
            }
        }
        Ok(found)
    }
    async fn busy(&self) -> Result<bool, Fail> {
        self.0.busy().await.ok_or((409, "obs_closed"))
    }
}

struct Source {
    name: String,
    key: String,
    size: [u64; 2],
}

fn names(list: &Value, field: &str) -> Vec<String> {
    list.as_array().into_iter().flatten().filter_map(|i| i[field].as_str().map(String::from)).collect()
}

/// Which overlay an address shows: "song", "song-k3x9", "chat?platform=Kick", "screen?id=brb". Other options are ignored.
fn key_of(url: &str, port: u16) -> Option<String> {
    let (host, path) = url.strip_prefix("http://")?.split_once('/')?;
    let host = host.to_ascii_lowercase();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return None;
    }
    let (path, query) = path.split('#').next()?.split_once('?').unwrap_or((path, ""));
    let id = if path == "overlay" { "chat" } else { path.strip_prefix("overlay/")? };
    let kind = kind_of(id)?;
    let option = |name: &str, known: &[&'static str]| query.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == name)
        .and_then(|p| known.iter().copied().find(|k| *k == p.1));
    Some(match kind {
        "screen" => format!("{id}?id={}", option("id", &SCREENS).unwrap_or("brb")),
        "chat" if id == kind => option("platform", &PLATFORMS).map_or("chat".into(), |p| format!("chat?platform={p}")),
        _ => id.into(),
    })
}

fn size(v: &Value) -> Option<[u64; 2]> {
    let side = |i: usize| v[i].as_u64().filter(|n| (16..=8192).contains(n));
    Some([side(0)?, side(1)?])
}

/// How much a source has to shrink to fit on the canvas. 1 when it already does.
fn fit(size: [u64; 2], canvas: (f64, f64)) -> f64 {
    let margin = canvas.1 * 0.02;
    1f64.min((canvas.0 - 2.0 * margin) / size[0] as f64).min((canvas.1 - 2.0 * margin) / size[1] as f64)
}

/// A first spot per overlay, so new ones don't pile up in a corner. Only shrinks what doesn't fit.
fn place(key: &str, size: [u64; 2], canvas: (f64, f64)) -> Value {
    let (ax, ay) = match key.split(['?', '-']).next().unwrap_or("") {
        "chat" => (0.0, 0.0),
        "featured" => (0.62, 0.78),
        "poll" => (1.0, 0.33),
        "song" => (1.0, 1.0),
        "topic" => (0.5, 0.0),
        "counter" => (1.0, 0.0),
        "timer" => (0.5, 0.3),
        "title" => (0.0, 1.0),
        "uptime" => (0.0, 0.0),
        "clock" => (0.0, 0.12),
        "alert" => (0.5, 0.12),
        "goal" => (0.5, 1.0),
        "latest" => (0.0, 0.7),
        "viewers" => (1.0, 0.12),
        "links" => (0.0, 0.88),
        "camera" => (1.0, 0.75),
        "emotes" => (0.0, 1.0),
        "speech" => (0.5, 0.9),
        _ => (0.5, 0.5),
    };
    let (w, h) = (size[0] as f64, size[1] as f64);
    let margin = canvas.1 * 0.02;
    let k = fit(size, canvas);
    let at = |anchor: f64, all: f64, side: f64| (margin + anchor * (all - 2.0 * margin - side * k)).round();
    json!({ "positionX": at(ax, canvas.0, w), "positionY": at(ay, canvas.1, h), "alignment": 5, "scaleX": k, "scaleY": k })
}

/// Scenes and which of our overlays each one has.
pub async fn look(obs: &Arc<ObsLink>, port: u16) -> Result<Value, Fail> {
    let s = Session::open(obs).await?;
    let program = s.call("GetCurrentProgramScene", json!({})).await?["currentProgramSceneName"].take();
    let studio = s.call("GetStudioModeEnabled", json!({})).await?["studioModeEnabled"] == true;
    let current = if studio { s.call("GetCurrentPreviewScene", json!({})).await?["currentPreviewSceneName"].take() } else { program.clone() };
    // OBS lists them from the bottom up.
    let mut scenes = names(&s.call("GetSceneList", json!({})).await?["scenes"], "sceneName");
    scenes.reverse();
    let sources = s.ours(port).await?;
    let mut has = serde_json::Map::new();
    for scene in scenes.iter().filter(|_| !sources.is_empty()) {
        let inside = s.inside(scene).await?;
        has.insert(scene.clone(), json!(sources.iter().filter(|x| inside.contains(&x.name)).map(|x| &x.key).collect::<Vec<_>>()));
    }
    let busy = s.busy().await?;
    Ok(json!({
        "scenes": scenes, "program": program, "current": current, "busy": busy, "has": has,
        "sources": sources.iter().map(|x| json!({ "key": x.key, "size": x.size })).collect::<Vec<_>>()
    }))
}

/// Whether viewers can see an overlay: "shown", "hidden" (its eye is off, in `scene`) or "missing".
/// `anywhere`: one for its own scene, like a break screen, only has to be in some scene.
/// Never waits for OBS: with it closed there is nothing to say.
pub async fn seen(obs: &Arc<ObsLink>, port: u16, body: &Value) -> Result<Value, Fail> {
    if let Some(e) = obs.problem() {
        return Err(fail(e));
    }
    let asked = body["key"].as_str().unwrap_or("");
    let split = |k: &str| { let (id, option) = k.split_once('?').unwrap_or((k, "")); (kind_of(id), option.to_string()) };
    let wanted = split(asked);
    if wanted.0.is_none() {
        return Err((400, "invalid"));
    }
    let s = Session(obs.clone());
    let all = s.ours(port).await?;
    // A copy does the same job.
    let mine: Vec<&Source> = all.iter().filter(|x| { let k = split(&x.key); k.0 == wanted.0 && (wanted.1.is_empty() || k.1 == wanted.1) }).collect();
    let scene = s.call("GetCurrentProgramScene", json!({})).await?["currentProgramSceneName"].take();
    if body["anywhere"] == true {
        let found = !mine.is_empty() && !s.items(&mine).await?.is_empty();
        return Ok(json!({ "state": if found { "shown" } else { "missing" }, "scene": scene }));
    }
    // Groups and scenes inside the scene count too. Each place once per way of getting there, so a loop ends.
    let mut places = vec![(scene.as_str().unwrap_or("").to_string(), false, true)];
    let (mut at, mut hidden) = (0, None);
    while let Some((place, group, on)) = places.get(at).cloned().filter(|_| !mine.is_empty()) {
        at += 1;
        let list = s.call(if group { "GetGroupSceneItemList" } else { "GetSceneItemList" }, json!({ "sceneName": place })).await?["sceneItems"].take();
        for i in list.as_array().into_iter().flatten() {
            let (name, on) = (i["sourceName"].as_str().unwrap_or(""), on && i["sceneItemEnabled"] != false);
            if mine.iter().any(|x| x.name == name) {
                if on {
                    return Ok(json!({ "state": "shown", "scene": scene }));
                }
                hidden.get_or_insert(place.clone());
            }
            let next = (name.to_string(), i["isGroup"] == true, on);
            if (next.1 || i["sourceType"] == "OBS_SOURCE_TYPE_SCENE") && !places.contains(&next) {
                places.push(next);
            }
        }
    }
    Ok(match hidden {
        Some(place) => json!({ "state": "hidden", "scene": place }),
        None => json!({ "state": "missing", "scene": scene }),
    })
}

/// Whether the source that speaks is in the scene on stream right now. With OBS closed or slow, no.
pub async fn heard(obs: &Arc<ObsLink>, port: u16) -> bool {
    if !obs.client.connected() {
        return false;
    }
    let look = async {
        let s = Session(obs.clone());
        for x in s.ours(port).await.unwrap_or_default().iter().filter(|x| x.key.split('-').next() == Some("speech")) {
            if s.call("GetSourceActive", json!({ "sourceName": x.name })).await.is_ok_and(|r| r["videoActive"] == true) {
                return true;
            }
        }
        false
    };
    tokio::time::timeout(Duration::from_secs(2), look).await.unwrap_or(false)
}

/// Saves the replay when OBS is keeping one. It is never turned on from here. What happened, and the file.
pub async fn replay(obs: &Arc<ObsLink>) -> (&'static str, String) {
    replay_within(obs, 20).await
}
async fn replay_within(obs: &Arc<ObsLink>, looks: usize) -> (&'static str, String) {
    if !obs.client.connected() {
        return ("closed", String::new());
    }
    // With the replay buffer not even set up, OBS refuses the question.
    if !obs.call("GetReplayBufferStatus", json!({})).await.is_ok_and(|r| r["outputActive"] == true) {
        return ("off", String::new());
    }
    let last = async || obs.call("GetLastReplayBufferReplay", json!({})).await.ok().and_then(|r| r["savedReplayPath"].as_str().map(String::from)).unwrap_or_default();
    let before = last().await;
    if let Err(e) = obs.call("SaveReplayBuffer", json!({})).await {
        crate::log::line(format!("[obs] the replay wasn't saved: {}", e.message));
        return ("failed", String::new());
    }
    for _ in 0..looks {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let path = last().await;
        if !path.is_empty() && path != before {
            return ("saved", path);
        }
    }
    ("unsure", String::new())
}

/// Tells the hub every ten seconds what OBS is sending, for as long as the program runs.
pub async fn watch(hub: Arc<Hub>, obs: Arc<ObsLink>) {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let seen = if obs.client.connected() { sending(&obs).await } else { None };
        hub.outputs(seen, crate::now());
    }
}

async fn sending(obs: &Arc<ObsLink>) -> Option<Seen> {
    let stream = obs.call("GetStreamStatus", json!({})).await.ok()?;
    let list = obs.call("GetOutputList", json!({})).await.ok()?;
    let on = stream["outputActive"] == true;
    Some(Seen { streaming: on.then(|| stream["outputDuration"].as_i64().unwrap_or(0)), extras: extras(&list) })
}

/// The stream outputs besides OBS's own: those of a vertical canvas or a multistream plugin. Not recordings or replays.
fn extras(list: &Value) -> Vec<(String, bool)> {
    list["outputs"].as_array().into_iter().flatten()
        .filter(|o| ["rtmp_output", "whip_output"].iter().any(|k| o["outputKind"] == *k))
        .filter_map(|o| Some((o["outputName"].as_str()?.to_string(), o["outputActive"] == true)))
        .filter(|(name, _)| !["", "simple_stream", "adv_stream"].contains(&name.as_str()) && !name.starts_with("rtmp multitrack"))
        .collect()
}

/// Adds the overlays a scene doesn't have yet. One that is already in OBS is reused, and nothing else is touched.
pub async fn add(obs: &Arc<ObsLink>, port: u16, body: &Value) -> Result<Value, Fail> {
    const INVALID: Fail = (400, "invalid");
    let scene = body["scene"].as_str().filter(|s| !s.is_empty()).ok_or(INVALID)?;
    let mut wanted = vec![];
    for i in body["items"].as_array().filter(|l| (1..=60).contains(&l.len())).ok_or(INVALID)? {
        let key = i["key"].as_str().ok_or(INVALID)?;
        if key_of(&format!("http://127.0.0.1:{port}/overlay/{key}"), port).as_deref() != Some(key) {
            return Err(INVALID);
        }
        let name: String = i["name"].as_str().unwrap_or(key).chars().filter(|c| !c.is_control()).take(60).collect();
        wanted.push((key, name, size(&i["size"]).ok_or(INVALID)?));
    }
    let s = Session::open(obs).await?;
    let canvas = s.canvas().await?;
    let mut sources = s.ours(port).await?;
    let mut inside = s.inside(scene).await?;
    let mut taken = names(&s.call("GetInputList", json!({})).await?["inputs"], "inputName");
    taken.extend(names(&s.call("GetSceneList", json!({})).await?["scenes"], "sceneName"));
    taken.extend(s.call("GetGroupList", json!({})).await?["groups"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(String::from)));
    let mut added = 0;
    for (key, label, size) in wanted {
        if sources.iter().any(|x| x.key == key && inside.contains(&x.name)) {
            continue;
        }
        // Hidden until it is in its place, so nothing jumps on screen.
        let mut reused = None;
        if let Some(x) = sources.iter().find(|x| x.key == key) {
            reused = match s.call("CreateSceneItem", json!({ "sceneName": scene, "sourceName": x.name, "sceneItemEnabled": false })).await {
                Ok(item) => Some((x.name.clone(), x.size, item)),
                // OBS keeps listing a deleted source for as long as a scene that isn't showing had it.
                Err(FAILED) => None,
                Err(e) => return Err(e),
            };
        }
        let (name, size, item) = match reused {
            Some(found) => found,
            None => {
                let name = (1..).map(|n| if n == 1 { label.clone() } else { format!("{label} ({n})") }).find(|n| !taken.contains(n)).unwrap_or(label);
                let talks = key.split('-').next() == Some("speech");
                let mut settings = json!({ "url": format!("http://127.0.0.1:{port}/overlay/{key}"), "width": size[0], "height": size[1] });
                if talks {
                    settings["reroute_audio"] = json!(true);
                }
                let item = s.call("CreateInput", json!({
                    "sceneName": scene, "inputName": name, "inputKind": "browser_source", "sceneItemEnabled": false, "inputSettings": settings
                })).await?;
                // So the streamer hears it too. Without this only the viewers would.
                if talks {
                    s.call("SetInputAudioMonitorType", json!({ "inputName": name, "monitorType": "OBS_MONITORING_TYPE_MONITOR_AND_OUTPUT" })).await?;
                }
                taken.push(name.clone());
                sources.push(Source { name: name.clone(), key: key.into(), size });
                (name, size, item)
            }
        };
        inside.push(name);
        let id = &item["sceneItemId"];
        s.call("SetSceneItemTransform", json!({ "sceneName": scene, "sceneItemId": id, "sceneItemTransform": place(key, size, canvas) })).await?;
        s.call("SetSceneItemEnabled", json!({ "sceneName": scene, "sceneItemId": id, "sceneItemEnabled": true })).await?;
        added += 1;
    }
    Ok(json!({ "ok": true, "added": added, "scene": scene }))
}

/// "chat" is also "chat?platform=Kick", but not a copy like "chat-k3x9".
fn covers(asked: &Value, key: &str) -> bool {
    asked.as_str().is_some_and(|k| k == key || key.strip_prefix(k).is_some_and(|rest| rest.starts_with('?')))
}

/// Follows a size change made in Control. A source that was given another size by hand grows and shrinks from that one.
/// With "reset" it goes back to the usual size, also where its corners were dragged. It keeps its place.
pub async fn resize(obs: &Arc<ObsLink>, port: u16, body: &Value) -> Result<Value, Fail> {
    let (from, to) = (size(&body["from"]), size(&body["to"]).ok_or((400, "invalid"))?);
    let s = Session::open(obs).await?;
    let mut changed = 0;
    let all = s.ours(port).await?;
    let mine: Vec<&Source> = all.iter().filter(|x| covers(&body["key"], &x.key)).collect();
    for x in &mine {
        let side = |i: usize| match from {
            Some(f) if f != x.size => (x.size[i] as f64 * to[i] as f64 / f[i] as f64).round().clamp(16.0, 8192.0) as u64,
            _ => to[i],
        };
        let next = [side(0), side(1)];
        if next != x.size {
            s.call("SetInputSettings", json!({ "inputName": x.name, "inputSettings": { "width": next[0], "height": next[1] }, "overlay": true })).await?;
            changed += 1;
        }
    }
    if body["reset"] == true && !mine.is_empty() {
        let k = fit(to, s.canvas().await?);
        for (scene, item) in s.items(&mine).await? {
            s.call("SetSceneItemTransform", json!({ "sceneName": scene, "sceneItemId": item["sceneItemId"],
                "sceneItemTransform": { "scaleX": k, "scaleY": k, "boundsType": "OBS_BOUNDS_NONE" } })).await?;
        }
    }
    Ok(json!({ "ok": true, "changed": changed }))
}

/// How big an overlay is in OBS, and whether that is another size than the usual one.
pub async fn source(obs: &Arc<ObsLink>, port: u16, body: &Value) -> Result<Value, Fail> {
    let to = size(&body["to"]).ok_or((400, "invalid"))?;
    let s = Session::open(obs).await?;
    let all = s.ours(port).await?;
    let mine: Vec<&Source> = all.iter().filter(|x| covers(&body["key"], &x.key)).collect();
    if mine.is_empty() {
        return Ok(json!({ "found": false }));
    }
    let k = fit(to, s.canvas().await?);
    let scales: Vec<[f64; 2]> = s.items(&mine).await?.iter().map(|(_, i)| {
        let t = &i["sceneItemTransform"];
        let bounds = t["boundsType"].as_str().is_some_and(|b| b != "OBS_BOUNDS_NONE");
        ["X", "Y"].map(|a| {
            // Inside a bounding box the scale says nothing, what it measures does.
            let shown = t[if a == "X" { "width" } else { "height" }].as_f64().zip(t[format!("source{}", if a == "X" { "Width" } else { "Height" })].as_f64()).filter(|(_, b)| *b > 0.0);
            match shown { Some((w, b)) if bounds => w / b, _ => t[format!("scale{a}")].as_f64().unwrap_or(1.0) }
        })
    }).collect();
    let odd = |v: &[f64; 2]| v.iter().any(|x| (x - k).abs() > 0.01);
    let x = mine.iter().find(|x| x.size != to).unwrap_or(&mine[0]);
    let scale = scales.iter().find(|v| odd(v));
    Ok(json!({ "found": true, "size": x.size, "scale": scale, "own": x.size != to || scale.is_some() }))
}

/// Overlays show sample content for a while, so there is something to see while placing them.
/// Never while OBS streams or records: it stops within a second of that starting.
pub async fn samples(hub: &Arc<Hub>, obs: &Arc<ObsLink>) -> Result<Value, Fail> {
    let s = Session::open(obs).await?;
    if s.busy().await? {
        return Err((409, "obs_busy"));
    }
    let until = hub.samples(true);
    let hub = hub.clone();
    tokio::spawn(async move {
        while hub.sampling() == until {
            if s.busy().await != Ok(false) {
                hub.samples(false);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    Ok(json!({ "ok": true }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use kosmik_core::obs::auth_string;
    use std::sync::Mutex;
    use tokio_tungstenite::tungstenite::{self, Message};

    /// A small OBS that speaks its protocol: password, scenes, sources, outputs.
    async fn fake(password: &'static str, world: Value) -> (Arc<ObsLink>, Arc<Mutex<Value>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let world = Arc::new(Mutex::new(world));
        let shared = world.clone();
        tokio::spawn(async move {
            while let Ok((tcp, _)) = listener.accept().await {
                let world = shared.clone();
                tokio::spawn(async move {
                    #[allow(clippy::result_large_err)]
                    let confirm = |_: &tungstenite::handshake::server::Request, mut r: tungstenite::handshake::server::Response| {
                        r.headers_mut().insert("Sec-WebSocket-Protocol", tungstenite::http::HeaderValue::from_static("obswebsocket.json"));
                        Ok(r)
                    };
                    let mut ws = tokio_tungstenite::accept_hdr_async(tcp, confirm).await.unwrap();
                    let _ = ws.send(Message::Text(json!({ "op": 0, "d": { "authentication": { "salt": "s", "challenge": "c" } } }).to_string().into())).await;
                    while let Some(Ok(Message::Text(t))) = ws.next().await {
                        let m: Value = serde_json::from_str(t.as_str()).unwrap();
                        let out = if m["op"] == 1 {
                            if m["d"]["authentication"] != auth_string(password, "s", "c") {
                                let _ = ws.close(Some(tungstenite::protocol::CloseFrame { code: 4009u16.into(), reason: "".into() })).await;
                                return;
                            }
                            json!({ "op": 2, "d": {} })
                        } else {
                            let data = reply(&mut world.lock().unwrap(), m["d"]["requestType"].as_str().unwrap(), &m["d"]["requestData"]);
                            json!({ "op": 7, "d": { "requestId": m["d"]["requestId"], "requestStatus": { "result": data.is_some(), "code": 100 }, "responseData": data } })
                        };
                        let _ = ws.send(Message::Text(out.to_string().into())).await;
                    }
                });
            }
        });
        (ObsLink::start(std::path::Path::new("."), Some(url), Some("pw".into()), Arc::new(|| None)), world)
    }
    fn reply(w: &mut Value, request: &str, d: &Value) -> Option<Value> {
        let text = |k: &str| d[k].as_str().unwrap_or("").to_string();
        let list = |w: &Value, k: &str, field: &str| w[k].as_object().unwrap().keys().map(|n| json!({ field: n })).collect::<Vec<_>>();
        Some(match request {
            "GetCurrentProgramScene" => json!({ "currentProgramSceneName": w["program"] }),
            "GetStudioModeEnabled" => json!({ "studioModeEnabled": w["preview"].is_string() }),
            "GetCurrentPreviewScene" => json!({ "currentPreviewSceneName": w["preview"] }),
            "GetSceneList" => json!({ "scenes": list(w, "scenes", "sceneName") }),
            "GetGroupList" => json!({ "groups": ["Overlays"] }),
            "GetReplayBufferStatus" => json!({ "outputActive": w["replay"].as_array()?.len() > 1 }),
            "GetLastReplayBufferReplay" => json!({ "savedReplayPath": w["replay"][0] }),
            "SaveReplayBuffer" => { if w["replay"][1].is_string() { w["replay"][0] = w["replay"][1].take(); } json!({}) }
            "GetVideoSettings" => json!({ "baseWidth": 1920, "baseHeight": 1080 }),
            "GetOutputList" => json!({ "outputs": [{ "outputKind": "replay_buffer", "outputActive": true }, { "outputKind": "rtmp_output", "outputActive": w["live"] }] }),
            "GetInputList" => json!({ "inputs": list(w, "inputs", "inputName") }),
            "GetInputSettings" => json!({ "inputSettings": w["inputs"][text("inputName")] }),
            "GetSceneItemList" => json!({ "sceneItems": w["scenes"].get(text("sceneName"))?.as_array()?.iter().enumerate().map(|(n, i)| {
                let mut i = i.clone();
                i["sceneItemId"] = json!(n + 1);
                i["sceneItemTransform"] = i["at"].clone();
                i
            }).collect::<Vec<_>>() }),
            "GetGroupSceneItemList" => json!({ "sceneItems": w["group"] }),
            "SetInputSettings" => { for (k, v) in d["inputSettings"].as_object()? { w["inputs"][text("inputName")][k] = v.clone(); } json!({}) }
            "CreateInput" | "CreateSceneItem" => {
                let name = text(if request == "CreateInput" { "inputName" } else { "sourceName" });
                if request == "CreateInput" { w["inputs"][&name] = d["inputSettings"].clone(); }
                if w["inputs"][&name]["removed"] == true { return None; }
                let items = w["scenes"][text("sceneName")].as_array_mut()?;
                items.push(json!({ "sourceName": name, "on": d["sceneItemEnabled"] }));
                json!({ "sceneItemId": items.len() })
            }
            "SetSceneItemTransform" | "SetSceneItemEnabled" => {
                let item = &mut w["scenes"][text("sceneName")][d["sceneItemId"].as_u64()? as usize - 1];
                if request == "SetSceneItemEnabled" { item["on"] = d["sceneItemEnabled"].clone() } else { for (k, v) in d["sceneItemTransform"].as_object()? { item["at"][k] = v.clone(); } }
                json!({})
            }
            _ => return None,
        })
    }

    #[test]
    fn addresses_say_which_overlay_they_show() {
        let key = |u: &str| key_of(u, 7450);
        assert_eq!(key("http://127.0.0.1:7450/overlay/song").as_deref(), Some("song"));
        assert_eq!(key("http://LOCALHOST:7450/overlay/chat?size=20&platform=Kick#x").as_deref(), Some("chat?platform=Kick"));
        assert_eq!(key("http://127.0.0.1:7450/overlay?platform=evil").as_deref(), Some("chat"));
        assert_eq!(key("http://127.0.0.1:7450/overlay/screen").as_deref(), Some("screen?id=brb"));
        assert_eq!(key("http://127.0.0.1:7450/overlay/screen-k3x9?id=ending").as_deref(), Some("screen-k3x9?id=ending"));
        assert_eq!(key("http://127.0.0.1:7450/overlay/chat-k3x9?platform=Kick").as_deref(), Some("chat-k3x9"));
        for other in ["http://127.0.0.1:7429/overlay/main", "http://127.0.0.1:7450/overlay/nope", "http://127.0.0.1:7450/overlay/chat-", "http://127.0.0.1:7450/overlay/chat-a/b", "https://example.com/overlay/song", "http://127.0.0.1:7450/dock/live", ""] {
            assert_eq!(key(other), None, "{other}");
        }
    }

    #[test]
    fn first_spots_stay_inside_the_canvas() {
        for canvas in [(1920.0, 1080.0), (1280.0, 720.0), (1080.0, 1920.0)] {
            for (key, size) in [("chat", [600, 900]), ("song", [540, 152]), ("uptime", [440, 100]), ("screen?id=brb", [2560, 1200])] {
                let p = place(key, size, canvas);
                let n = |k: &str| p[k].as_f64().unwrap();
                assert!(n("positionX") >= 0.0 && n("positionX") + size[0] as f64 * n("scaleX") <= canvas.0 + 1.0, "{key} {canvas:?} {p}");
                assert!(n("positionY") >= 0.0 && n("positionY") + size[1] as f64 * n("scaleY") <= canvas.1 + 1.0, "{key} {canvas:?} {p}");
            }
        }
        assert_eq!(place("song", [540, 152], (1920.0, 1080.0))["scaleX"], 1.0);
    }

    #[tokio::test]
    async fn adds_once_reuses_across_scenes_and_leaves_the_rest_alone() {
        let (obs, world) = fake("pw", json!({
            "program": "Game", "preview": "Break", "live": true, "group": [{ "sourceName": "Old chat" }],
            "scenes": { "Break": [], "Game": [{ "sourceName": "Overlays", "isGroup": true }], "Kosmik · Song": [] },
            "inputs": { "Cam": { "url": "https://example.com" }, "Old chat": { "url": "http://localhost:7450/overlay?size=20", "width": 500, "height": 800 } }
        })).await;
        let before = look(&obs, 7450).await.unwrap();
        assert_eq!((&before["current"], &before["busy"], &before["has"]["Game"]), (&json!("Break"), &json!(true), &json!(["chat"])));
        let body = |scene: &str| json!({ "scene": scene, "items": [{ "key": "chat", "name": "Kosmik · Chat", "size": [600, 900] }, { "key": "song", "name": "Kosmik · Song", "size": [540, 152] }] });
        assert_eq!(add(&obs, 7450, &body("Game")).await.unwrap()["added"], 1, "chat is in a group there");
        assert_eq!(add(&obs, 7450, &body("Game")).await.unwrap()["added"], 0);
        assert_eq!(add(&obs, 7450, &body("Break")).await.unwrap()["added"], 2);
        assert_eq!(add(&obs, 7450, &json!({ "scene": "Game", "items": [{ "key": "../dock", "size": [10, 10] }] })).await, Err((400, "invalid")));
        {
            let w = world.lock().unwrap();
            assert_eq!(w["inputs"].as_object().unwrap().len(), 3);
            assert_eq!(w["inputs"]["Kosmik · Song (2)"], json!({ "url": "http://127.0.0.1:7450/overlay/song", "width": 540, "height": 152 }));
            assert_eq!(w["inputs"]["Old chat"]["width"], 500, "a size chosen by hand stays");
            assert_eq!(w["scenes"]["Break"].as_array().unwrap().iter().filter(|i| i["on"] == true && i["at"].is_object()).count(), 2);
        }
        world.lock().unwrap()["inputs"]["Kosmik · Topic"] = json!({ "url": "http://127.0.0.1:7450/overlay/topic", "removed": true });
        let topic = json!({ "scene": "Break", "items": [{ "key": "topic", "name": "Kosmik · Topic", "size": [800, 180] }] });
        assert_eq!(add(&obs, 7450, &topic).await.unwrap()["added"], 1, "a deleted source that OBS still lists");
        assert_eq!(world.lock().unwrap()["inputs"]["Kosmik · Topic (2)"]["width"], 800);
        let to = json!([702, 198]);
        assert_eq!(resize(&obs, 7450, &json!({ "key": "song", "from": [540, 152], "to": to })).await.unwrap()["changed"], 1);
        // The chat is 500 x 800 by hand: half as big again starts from there.
        assert_eq!(resize(&obs, 7450, &json!({ "key": "chat", "from": [600, 900], "to": [900, 1350] })).await.unwrap()["changed"], 1);
        assert_eq!(world.lock().unwrap()["inputs"]["Old chat"]["width"], 750);
        assert_eq!(world.lock().unwrap()["inputs"]["Old chat"]["height"], 1200);
        let song = |to: Value| json!({ "key": "song", "to": to, "reset": true });
        assert_eq!(source(&obs, 7450, &song(to.clone())).await.unwrap(), json!({ "found": true, "size": to, "scale": null, "own": false }));
        assert_eq!(source(&obs, 7450, &json!({ "key": "poll", "to": to })).await.unwrap()["found"], false);
        {
            let mut w = world.lock().unwrap();
            w["inputs"]["Kosmik · Song (2)"]["width"] = json!(900);
            let item = w["scenes"]["Break"].as_array_mut().unwrap().iter_mut().find(|i| i["sourceName"] == "Kosmik · Song (2)").unwrap();
            item["at"] = json!({ "positionX": 40, "scaleX": 1.5, "scaleY": 2.0, "boundsType": "OBS_BOUNDS_NONE" });
        }
        assert_eq!(source(&obs, 7450, &song(json!([540, 152]))).await.unwrap(), json!({ "found": true, "size": [900, 198], "scale": [1.5, 2.0], "own": true }));
        resize(&obs, 7450, &song(json!([540, 152]))).await.unwrap();
        assert_eq!(source(&obs, 7450, &song(json!([540, 152]))).await.unwrap()["own"], false);
        assert!(world.lock().unwrap()["scenes"]["Break"].as_array().unwrap().iter().any(|i| i["at"]["positionX"] == 40), "it stays where it was");
        assert_eq!(resize(&obs, 7450, &json!({ "key": "chat", "to": to })).await.unwrap()["changed"], 1);
    }

    #[tokio::test]
    async fn knows_whether_viewers_can_see_an_overlay() {
        let scene = |name: &str, on: bool| json!({ "sourceName": name, "sourceType": "OBS_SOURCE_TYPE_SCENE", "sceneItemEnabled": on });
        let url = |key: &str| json!({ "url": format!("http://127.0.0.1:7450/overlay/{key}") });
        let (obs, world) = fake("pw", json!({
            "program": "Game", "preview": null, "live": true, "group": [{ "sourceName": "Counter" }],
            "scenes": {
                "Game": [{ "sourceName": "Topic" }, { "sourceName": "Overlays", "isGroup": true }, scene("Common", true), scene("Off", false)],
                // Common and Loop hold each other.
                "Common": [scene("Loop", true)], "Loop": [{ "sourceName": "Poll copy" }, scene("Common", true)],
                "Off": [{ "sourceName": "Timer" }], "Break": [{ "sourceName": "Back soon" }], "Other": [{ "sourceName": "Song" }]
            },
            "inputs": { "Topic": url("topic"), "Counter": url("counter"), "Poll copy": url("poll-k3x9"), "Timer": url("timer"), "Back soon": url("screen?id=brb"), "Song": url("song") }
        })).await;
        obs.ready().await.unwrap();
        let ask = async |key: &str, anywhere: bool| {
            let r = seen(&obs, 7450, &json!({ "key": key, "anywhere": anywhere })).await.unwrap();
            (r["state"].as_str().unwrap().to_string(), r["scene"].as_str().unwrap().to_string())
        };
        let is = |state: &str, scene: &str| (state.to_string(), scene.to_string());
        for (key, state, place) in [("topic", "shown", "Game"), ("counter", "shown", "Game"), ("poll", "shown", "Game"), ("timer", "hidden", "Off"), ("song", "missing", "Game"), ("credits", "missing", "Game")] {
            assert_eq!(ask(key, false).await, is(state, place), "{key}");
        }
        assert_eq!(ask("screen?id=brb", true).await.0, "shown");
        assert_eq!(ask("screen?id=ending", true).await.0, "missing");
        world.lock().unwrap()["scenes"]["Game"][0]["sceneItemEnabled"] = json!(false);
        assert_eq!(ask("topic", false).await, is("hidden", "Game"));
        assert_eq!(seen(&obs, 7450, &json!({ "key": "nope" })).await, Err((400, "invalid")));
        let closed = ObsLink::start(std::path::Path::new("."), Some("ws://127.0.0.1:1".into()), None, Arc::new(|| None));
        assert!(seen(&closed, 7450, &json!({ "key": "poll" })).await.is_err());
        assert_eq!(replay(&closed).await.0, "closed");
    }

    #[tokio::test]
    async fn saves_the_replay_only_when_obs_keeps_one() {
        // What was saved last, and what the next save gives.
        let (obs, world) = fake("pw", json!({ "replay": null })).await;
        obs.ready().await.unwrap();
        assert_eq!(replay(&obs).await, ("off", String::new()));
        world.lock().unwrap()["replay"] = json!(["D:/old.mkv", "D:/new.mkv"]);
        assert_eq!(replay(&obs).await, ("saved", "D:/new.mkv".into()));
        // OBS says yes and no new file shows up: the old one isn't this moment's.
        assert_eq!(replay_within(&obs, 2).await, ("unsure", String::new()));
    }

    #[test]
    fn only_extra_streams_count_as_outputs() {
        let o = |name: &str, kind: &str| json!({ "outputName": name, "outputKind": kind, "outputActive": true });
        let list = json!({ "outputs": [o("adv_stream", "rtmp_output"), o("Replay Buffer", "replay_buffer"), o("adv_file_output", "ffmpeg_muxer"), o("virtualcam_output", "virtualcam_output"), o("Vertical", "rtmp_output")] });
        assert_eq!(extras(&list), [("Vertical".to_string(), true)]);
    }

    #[tokio::test]
    async fn says_why_obs_cannot_be_reached() {
        let (obs, _) = fake("other", json!({})).await;
        assert_eq!(look(&obs, 7450).await, Err((409, "obs_auth")));
    }
}
