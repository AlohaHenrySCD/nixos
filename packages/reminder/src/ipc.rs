use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream as StdUnixStream;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::logic::Tab;
use crate::screentime::LiveSession;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum DaemonRequest {
    Ping,
    Status,
    Unlock {
        #[serde(default)]
        bypass_cooldown: bool,
    },
    Open {
        tab: Tab,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonResponse {
    pub ok: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub tab: Option<Tab>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub active_seconds: u64,
    #[serde(default)]
    pub live_session: Option<LiveSession>,
}

impl DaemonResponse {
    pub fn ok_msg(msg: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: Some(msg.into()),
            tab: None,
            locked: false,
            active_seconds: 0,
            live_session: None,
        }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: Some(msg.into()),
            tab: None,
            locked: false,
            active_seconds: 0,
            live_session: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum UiCommand {
    Open {
        tab: Tab,
        #[serde(default)]
        fullscreen: bool,
    },
    Toggle {
        tab: Tab,
        #[serde(default)]
        close_any_tab: bool,
        #[serde(default)]
        fullscreen: bool,
    },
    Close,
}

pub fn send_daemon_request_sync(sock_path: &Path, req: &DaemonRequest) -> Result<DaemonResponse> {
    send_daemon_request_sync_timeout(sock_path, req, Duration::from_secs(2))
}

pub fn send_daemon_request_sync_timeout(
    sock_path: &Path,
    req: &DaemonRequest,
    timeout: Duration,
) -> Result<DaemonResponse> {
    let mut stream = StdUnixStream::connect(sock_path)
        .with_context(|| format!("连接 daemon socket 失败: {}", sock_path.display()))?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;

    let mut payload = serde_json::to_string(req)?;
    payload.push('\n');
    stream.write_all(payload.as_bytes())?;
    stream.flush()?;

    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let resp: DaemonResponse =
        serde_json::from_str(line.trim()).context("解析 daemon 响应失败")?;
    Ok(resp)
}

pub fn try_send_ui_command(sock_path: &Path, cmd: &UiCommand) -> bool {
    let Ok(mut stream) = StdUnixStream::connect(sock_path) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let Ok(mut payload) = serde_json::to_string(cmd) else {
        return false;
    };
    payload.push('\n');
    stream.write_all(payload.as_bytes()).is_ok() && stream.flush().is_ok()
}
