//! The one connection to OBS every part uses: the client that stays connected, and where it finds OBS.

use crate::connection::{Connection, ReadSettings};
use crate::obs::{ObsClient, ObsError, read_obs_settings};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Why a request to OBS couldn't be done. `code` is what the pages have a text for: "obs_not_found",
/// "obs_off", "obs_closed", "obs_auth" or "obs_failed" (OBS refused it: see `status` and `message`).
#[derive(Debug, Clone, PartialEq)]
pub struct LinkError {
    pub code: &'static str,
    pub message: String,
    pub status: Option<i64>,
}

impl LinkError {
    fn new(code: &'static str, message: &str) -> Self {
        LinkError { code, message: message.into(), status: None }
    }
}

pub struct ObsLink {
    pub client: ObsClient,
    pub connection: Arc<Connection>,
}

/// OBS's own WebSocket settings on this PC.
pub fn local_settings() -> ReadSettings {
    let app_data = std::env::var_os("APPDATA").map(PathBuf::from);
    Arc::new(move || read_obs_settings(app_data.as_deref()))
}

impl ObsLink {
    /// Connects and stays connected, on the current runtime. `url` and `password` are fixed for this run.
    pub fn start(dir: &Path, url: Option<String>, password: Option<String>, read: ReadSettings) -> Arc<ObsLink> {
        let client = ObsClient::new(Duration::from_secs(3), Duration::from_secs(5));
        let connection = Connection::load(client.clone(), dir, url, password, read);
        connection.watch();
        // restart() rather than start(): it says "connecting" at once, so ready() waits for this first try.
        client.restart();
        Arc::new(ObsLink { client, connection })
    }

    /// Why OBS can't be asked right now; None when it can.
    pub fn problem(&self) -> Option<LinkError> {
        let state = self.client.status().state;
        if state == "connected" {
            return None;
        }
        if self.connection.source() == "auto" {
            match self.connection.detected() {
                None => return Some(LinkError::new("obs_not_found", "OBS's settings weren't found on this PC")),
                Some(d) if !d.enabled => return Some(LinkError::new("obs_off", "OBS's WebSocket server is off")),
                _ => {}
            }
        }
        Some(match state.as_str() {
            "auth_failed" => LinkError::new("obs_auth", "OBS rejected the WebSocket password"),
            _ => LinkError::new("obs_closed", "OBS is not running or its WebSocket server is off"),
        })
    }

    /// Ok once connected. When it isn't, tries right away instead of at the next retry, and says why not.
    pub async fn ready(&self) -> Result<(), LinkError> {
        if self.client.connected() {
            return Ok(());
        }
        self.connection.look_again();
        if let Some(e) = self.problem().filter(|e| matches!(e.code, "obs_not_found" | "obs_off")) {
            return Err(e);
        }
        if self.client.status().state == "disconnected" {
            self.client.restart();
        }
        self.connection.settled(Duration::from_secs(4)).await;
        self.problem().map_or(Ok(()), Err)
    }

    pub async fn call(&self, request: &str, data: Value) -> Result<Value, LinkError> {
        self.client.call(request, data).await.map_err(|ObsError { message, code }| match code {
            Some(_) => LinkError { code: "obs_failed", message, status: code },
            None if self.client.connected() => LinkError::new("obs_failed", &message),
            None => LinkError::new("obs_closed", &message),
        })
    }

    /// Streaming or recording with any output, also those of multistream plugins. None: OBS can't be asked.
    pub async fn busy(&self) -> Option<bool> {
        let list = self.client.call("GetOutputList", json!({})).await.ok()?;
        Some(list["outputs"].as_array()?.iter().any(|o| o["outputActive"] == true && !matches!(o["outputKind"].as_str(), Some("replay_buffer" | "virtualcam_output"))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_obs::{FakeObs, item};
    use crate::obs::ObsSettings;

    fn found(enabled: bool, url: &str, password: &str) -> ReadSettings {
        let s = ObsSettings { enabled, port: 1, auth_required: true, url: url.into(), password: password.into() };
        Arc::new(move || Some(s.clone()))
    }

    #[tokio::test]
    async fn one_connection_answers_and_every_failure_has_its_code() {
        let fake = FakeObs::start("pw", vec![("Live", vec![item(1, "Camera", 0.0, 0.0)])]).await;
        let dir = tempfile::tempdir().unwrap();
        let link = ObsLink::start(dir.path(), None, None, found(true, &fake.url, "pw"));
        link.ready().await.unwrap();
        assert_eq!(link.call("GetCurrentProgramScene", json!({})).await.unwrap()["currentProgramSceneName"], "Live");
        let refused = link.call("GetSceneItemList", json!({ "sceneName": "Nope" })).await.unwrap_err();
        assert_eq!((refused.code, refused.status), ("obs_failed", Some(600)));
        assert_eq!(fake.connections(), 1);

        let code = async |read: ReadSettings| ObsLink::start(dir.path(), None, None, read).ready().await.unwrap_err().code;
        assert_eq!(code(Arc::new(|| None)).await, "obs_not_found");
        assert_eq!(code(found(false, &fake.url, "pw")).await, "obs_off");
        assert_eq!(code(found(true, &fake.url, "nope")).await, "obs_auth");
        assert_eq!(code(found(true, "ws://127.0.0.1:1", "")).await, "obs_closed");
    }
}
