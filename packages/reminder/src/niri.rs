use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::mpsc;

use crate::screentime::ActiveWindow;

#[derive(Debug, Default)]
pub struct NiriWindowState {
    windows: HashMap<u64, ActiveWindow>,
    focused_id: Option<u64>,
}

impl NiriWindowState {
    pub fn current_focus(&self) -> Option<ActiveWindow> {
        self.focused_id
            .and_then(|id| self.windows.get(&id).cloned())
    }

    /// 解析单行 Niri EventStream JSON。
    /// 若当前焦点窗口发生变化（切换窗口、关闭、标题或 app_id 变更），返回 `Some(new_focus)`。
    pub fn apply_event_line(&mut self, line: &str) -> Option<Option<ActiveWindow>> {
        let val: Value = serde_json::from_str(line).ok()?;
        let obj = val.as_object()?;
        let prev = self.current_focus();

        if let Some(payload) = obj.get("WindowsChanged") {
            self.windows.clear();
            self.focused_id = None;
            if let Some(list) = payload.get("windows").and_then(Value::as_array) {
                for w in list {
                    if let Some((id, info, focused)) = parse_window_obj(w) {
                        self.windows.insert(id, info);
                        if focused {
                            self.focused_id = Some(id);
                        }
                    }
                }
            }
        } else if let Some(payload) = obj.get("WindowOpenedOrChanged") {
            if let Some(w) = payload.get("window") {
                if let Some((id, info, focused)) = parse_window_obj(w) {
                    self.windows.insert(id, info);
                    if focused {
                        self.focused_id = Some(id);
                    } else if self.focused_id == Some(id) {
                        self.focused_id = None;
                    }
                }
            }
        } else if let Some(payload) = obj.get("WindowClosed") {
            if let Some(id) = payload.get("id").and_then(Value::as_u64) {
                self.windows.remove(&id);
                if self.focused_id == Some(id) {
                    self.focused_id = None;
                }
            }
        } else {
            let payload = obj.get("WindowFocusChanged")?;
            self.focused_id = payload.get("id").and_then(Value::as_u64);
        }

        let next = self.current_focus();
        if next != prev {
            Some(next)
        } else {
            None
        }
    }
}

fn parse_window_obj(w: &Value) -> Option<(u64, ActiveWindow, bool)> {
    let id = w.get("id").and_then(Value::as_u64)?;
    let app_id = w
        .get("app_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let title = w
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let focused = w
        .get("is_focused")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Some((id, ActiveWindow { app_id, title }, focused))
}

/// 枚举当前可用的 Niri IPC socket 候选列表（按修改时间从新到旧排序，
/// 避免长期运行的 systemd 服务沿用已重启旧 Niri 会话的死 `$NIRI_SOCKET`）。
pub fn discover_niri_socket_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if let Ok(entries) = std::fs::read_dir(runtime_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let s = name.to_string_lossy();
                if s.starts_with("niri.") && s.ends_with(".sock") {
                    let mtime = entry
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    candidates.push((mtime, entry.path()));
                }
            }
        }
    }
    candidates.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut out: Vec<PathBuf> = candidates.into_iter().map(|(_, p)| p).collect();

    if let Ok(sock) = std::env::var("NIRI_SOCKET") {
        let env_path = PathBuf::from(sock);
        if env_path.exists() && !out.contains(&env_path) {
            out.push(env_path);
        }
    }
    out
}

pub async fn run_event_stream_loop(tx: mpsc::UnboundedSender<Option<ActiveWindow>>) {
    let mut backoff_secs = 1u64;
    loop {
        match stream_once(&tx).await {
            Ok(()) => {
                tracing::info!("niri EventStream 已断开，清空当前焦点并准备重连");
                backoff_secs = 1;
            }
            Err(err) => {
                tracing::warn!(error = %err, retry_in = backoff_secs, "niri IPC 连接失败");
            }
        }
        // 断线后立刻清空焦点，避免把失联期间的时长错误累计到断线前的最后一个窗口
        if tx.send(None).is_err() {
            return;
        }
        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
        backoff_secs = (backoff_secs * 2).min(15);
    }
}

async fn connect_first_live_niri_socket() -> Result<(PathBuf, UnixStream)> {
    let candidates = discover_niri_socket_candidates();
    if candidates.is_empty() {
        bail!("未找到任何 niri.*.sock 或 NIRI_SOCKET");
    }
    let mut last_err = None;
    for path in &candidates {
        match UnixStream::connect(path).await {
            Ok(stream) => return Ok((path.clone(), stream)),
            Err(err) => {
                last_err = Some((path.clone(), err));
            }
        }
    }
    if let Some((path, err)) = last_err {
        Err(err).with_context(|| {
            format!(
                "所有候选 Niri socket 均不可连接（共 {} 个，最后尝试: {}）",
                candidates.len(),
                path.display()
            )
        })
    } else {
        bail!("连接 Niri socket 失败")
    }
}

async fn stream_once(tx: &mpsc::UnboundedSender<Option<ActiveWindow>>) -> Result<()> {
    let (socket_path, stream) = connect_first_live_niri_socket().await?;
    let (reader, mut writer) = stream.into_split();
    writer
        .write_all(b"\"EventStream\"\n")
        .await
        .context("发送 EventStream 请求失败")?;
    writer.flush().await?;

    let mut lines = BufReader::new(reader).lines();
    let Some(ack) = lines.next_line().await? else {
        bail!("niri EventStream 未返回确认");
    };
    if !ack.contains("\"Ok\"") {
        bail!("niri EventStream 被拒绝: {ack}");
    }

    tracing::info!(socket = %socket_path.display(), "已订阅 niri EventStream");
    let mut state = NiriWindowState::default();
    let mut emitted_initial = false;

    while let Some(line) = lines.next_line().await? {
        if let Some(change) = state.apply_event_line(&line) {
            emitted_initial = true;
            if tx.send(change).is_err() {
                return Ok(());
            }
        } else if !emitted_initial
            && serde_json::from_str::<Value>(&line)
                .ok()
                .and_then(|v| v.get("WindowsChanged").map(|_| ()))
                .is_some()
        {
            emitted_initial = true;
            if tx.send(state.current_focus()).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}
