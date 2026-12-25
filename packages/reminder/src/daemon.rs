use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use chrono::Local;
use futures_util::StreamExt;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, Mutex};
use zbus::zvariant::Value;

use crate::config::{AppPaths, Config};
use crate::ipc::{DaemonRequest, DaemonResponse};
use crate::logic::{is_sleep_jump, RhythmAction, RhythmStateMachine, Tab};
use crate::niri;
use crate::screentime::{
    archive_day, logical_date_for_ts, logical_today, ActiveSessionTracker, ScreentimeDb,
};
use crate::trails::DailyFile;

struct SharedDaemonState {
    tracker: ActiveSessionTracker,
    rhythm: RhythmStateMachine,
    paths: AppPaths,
    config: Config,
    pending_notif_ids: HashSet<u32>,
}

#[derive(Debug)]
enum NotifyEvent {
    ActionInvoked { id: u32, action_key: String },
    Closed { id: u32 },
}

pub async fn run_daemon(paths: AppPaths, config: Config) -> Result<()> {
    paths.ensure_dirs()?;

    // 防止重复启动多个 daemon 实例
    if paths.daemon_sock.exists() {
        if crate::ipc::send_daemon_request_sync(&paths.daemon_sock, &DaemonRequest::Ping).is_ok() {
            anyhow::bail!("reminder daemon 已在运行 ({})", paths.daemon_sock.display());
        }
        let _ = fs::remove_file(&paths.daemon_sock);
    }

    let listener = UnixListener::bind(&paths.daemon_sock)
        .with_context(|| format!("绑定 daemon socket 失败: {}", paths.daemon_sock.display()))?;
    let sock_path_cleanup = paths.daemon_sock.clone();

    let db = ScreentimeDb::open(&paths.screentime_db)?;
    let tracker = ActiveSessionTracker::new(db, config.clone());
    let rhythm = RhythmStateMachine::new(
        config.hourly_reminder_minutes,
        config.unlock_cooldown_seconds,
    );

    let shared = Arc::new(Mutex::new(SharedDaemonState {
        tracker,
        rhythm,
        paths: paths.clone(),
        config: config.clone(),
        pending_notif_ids: HashSet::new(),
    }));

    // 启动补档：若昨日在 SQLite 中有使用记录，补写/更新昨日留档
    {
        let day_start_hour = config.day_start_hour();
        if let Some(yesterday) = logical_today(day_start_hour).pred_opt() {
            let st = shared.lock().await;
            match archive_day(st.tracker.db(), &st.paths, &st.config, yesterday, None, true) {
                Ok(true) => tracing::info!(date = %yesterday, "启动时已补齐昨日屏幕使用时间留档"),
                Ok(false) => {}
                Err(err) => tracing::warn!(date = %yesterday, error = %err, "启动补档昨日屏幕使用时间失败"),
            }
        }
    }

    // 1. Niri 焦点事件流
    let (niri_tx, mut niri_rx) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        niri::run_event_stream_loop(niri_tx).await;
    });

    // 2. login1 休眠监听
    let (sleep_tx, mut sleep_rx) = mpsc::unbounded_channel::<bool>();
    tokio::spawn(async move {
        run_login1_sleep_watcher(sleep_tx).await;
    });

    // 3. D-Bus 会话总线通知（发送 + 点击回调）
    let (notif_ev_tx, mut notif_ev_rx) = mpsc::unbounded_channel::<NotifyEvent>();
    let session_conn = match zbus::Connection::session().await {
        Ok(conn) => {
            let conn_clone = conn.clone();
            tokio::spawn(async move {
                run_notification_listener(conn_clone, notif_ev_tx).await;
            });
            Some(conn)
        }
        Err(err) => {
            tracing::warn!(error = %err, "连接 D-Bus session bus 失败，桌面通知暂不可用");
            None
        }
    };

    let current_uid = unsafe { libc::geteuid() };
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_wall = Local::now().timestamp();
    let mut last_mono = Instant::now();
    let mut secs_since_flush = 0u64;
    let mut secs_since_archive = 0u64;
    let mut last_logical_day = logical_today(config.day_start_hour());

    // 初始化锁屏状态；若启动时未锁屏且今日尚未规划，稍等 Niri 稳定后自动打开全屏 Plan 页
    let open_plan_on_startup = {
        let initially_locked = is_swaylock_running(current_uid);
        let mut st = shared.lock().await;
        let now_ts = Local::now().timestamp();
        if initially_locked {
            let _ = st.rhythm.on_lock_changed(true, now_ts, false);
            let _ = st.tracker.pause(now_ts);
            false
        } else if !is_today_planned(&st.config.resolved_trails_dir(), st.config.day_start_hour()) {
            let _ = st.rhythm.on_manual_unlock(now_ts, false, true);
            true
        } else {
            false
        }
    };
    if open_plan_on_startup {
        tracing::info!("守护进程启动时今日尚未规划，准备自动打开全屏 plan 页");
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(800)).await;
            spawn_ui(Tab::Plan, true);
        });
    }

    tracing::info!(
        socket = %paths.daemon_sock.display(),
        hourly_minutes = config.hourly_reminder_minutes,
        cooldown_secs = config.unlock_cooldown_seconds,
        "reminder daemon 已启动"
    );

    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .context("注册 SIGTERM 监听失败")?;

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("收到 Ctrl+C，正在退出 daemon");
                break;
            }
            _ = sigterm.recv() => {
                tracing::info!("收到 SIGTERM，正在退出 daemon");
                break;
            }
            accept_res = listener.accept() => {
                match accept_res {
                    Ok((stream, _)) => {
                        let shared_c = shared.clone();
                        tokio::spawn(async move {
                            if let Err(err) = handle_ipc_conn(stream, shared_c).await {
                                tracing::warn!(error = %err, "处理 IPC 请求失败");
                            }
                        });
                    }
                    Err(err) => {
                        tracing::warn!(error = %err, "accept daemon socket 失败");
                    }
                }
            }
            Some(focus) = niri_rx.recv() => {
                let now_ts = Local::now().timestamp();
                let mut st = shared.lock().await;
                if let Err(err) = st.tracker.set_focus(focus, now_ts) {
                    tracing::warn!(error = %err, "更新焦点窗口统计失败");
                }
            }
            Some(sleeping) = sleep_rx.recv() => {
                let now_ts = Local::now().timestamp();
                let actions = {
                    let mut st = shared.lock().await;
                    let planned = if !sleeping {
                        is_today_planned(&st.config.resolved_trails_dir(), st.config.day_start_hour())
                    } else {
                        false
                    };
                    st.rhythm.on_sleep_changed(sleeping, now_ts, planned)
                };
                execute_actions(actions, now_ts, &shared, session_conn.as_ref()).await;
            }
            Some(ev) = notif_ev_rx.recv() => {
                match ev {
                    NotifyEvent::ActionInvoked { id, action_key } => {
                        let matched = {
                            let mut st = shared.lock().await;
                            st.pending_notif_ids.remove(&id)
                        };
                        if matched && action_key == "default" {
                            spawn_ui(Tab::Check, false);
                        }
                    }
                    NotifyEvent::Closed { id } => {
                        let mut st = shared.lock().await;
                        st.pending_notif_ids.remove(&id);
                    }
                }
            }
            _ = tick.tick() => {
                let now_ts = Local::now().timestamp();
                let now_mono = Instant::now();
                let prev_wall = last_wall;
                let wall_delta = now_ts.saturating_sub(prev_wall);
                let mono_delta = now_mono.duration_since(last_mono).as_secs() as i64;
                last_wall = now_ts;
                last_mono = now_mono;

                let locked = is_swaylock_running(current_uid);
                let jumped = is_sleep_jump(wall_delta, mono_delta);
                let tick_secs = mono_delta.max(1) as u64;

                let mut actions = Vec::new();
                {
                    let mut st = shared.lock().await;
                    let lock_changed = locked != st.rhythm.is_locked();
                    let need_plan_check = jumped || (lock_changed && !locked);
                    let planned = if need_plan_check {
                        is_today_planned(&st.config.resolved_trails_dir(), st.config.day_start_hour())
                    } else {
                        false
                    };
                    if jumped {
                        tracing::info!(
                            prev_wall,
                            now_ts,
                            wall_delta,
                            mono_delta,
                            "检测到系统壁钟跳变，按休眠恢复处理"
                        );
                        actions.extend(
                            st.rhythm
                                .on_resume_after_clock_jump(prev_wall, now_ts, planned),
                        );
                    }
                    if lock_changed {
                        actions.extend(st.rhythm.on_lock_changed(locked, now_ts, planned));
                    }
                    actions.extend(st.rhythm.on_tick(tick_secs));
                }

                execute_actions(actions, now_ts, &shared, session_conn.as_ref()).await;

                secs_since_flush = secs_since_flush.saturating_add(tick_secs);
                secs_since_archive = secs_since_archive.saturating_add(tick_secs);

                let cur_logical_day = logical_today(config.day_start_hour());
                if cur_logical_day != last_logical_day {
                    let prev_day = last_logical_day;
                    last_logical_day = cur_logical_day;
                    secs_since_flush = 0;
                    secs_since_archive = 0;
                    let mut st = shared.lock().await;
                    if let Err(err) = st.tracker.flush(now_ts) {
                        tracing::warn!(error = %err, "跨日 flush screentime.db 失败");
                    }
                    match archive_day(st.tracker.db(), &st.paths, &st.config, prev_day, None, true) {
                        Ok(true) => tracing::info!(date = %prev_day, "逻辑日切换，已留档前一日屏幕使用时间"),
                        Ok(false) => {}
                        Err(err) => tracing::warn!(date = %prev_day, error = %err, "跨日留档屏幕使用时间失败"),
                    }
                } else if secs_since_flush >= 15 {
                    secs_since_flush = 0;
                    let mut st = shared.lock().await;
                    if let Err(err) = st.tracker.flush(now_ts) {
                        tracing::warn!(error = %err, "定期写入 screentime.db 失败");
                    }
                    if secs_since_archive >= 300 {
                        secs_since_archive = 0;
                        if let Err(err) = archive_day(
                            st.tracker.db(),
                            &st.paths,
                            &st.config,
                            cur_logical_day,
                            None,
                            false,
                        ) {
                            tracing::warn!(date = %cur_logical_day, error = %err, "定期留档今日屏幕使用时间失败");
                        }
                    }
                }
            }
        }
    }

    // 优雅退出：落盘当前活跃窗口、更新今日留档并清理 socket
    {
        let now_ts = Local::now().timestamp();
        let mut st = shared.lock().await;
        if let Err(err) = st.tracker.flush_and_clear(now_ts) {
            tracing::warn!(error = %err, "退出时 flush screentime 失败");
        }
        let today = logical_today(st.config.day_start_hour());
        if let Err(err) = archive_day(st.tracker.db(), &st.paths, &st.config, today, None, false) {
            tracing::warn!(date = %today, error = %err, "退出时留档今日屏幕使用时间失败");
        }
    }
    let _ = fs::remove_file(&sock_path_cleanup);
    Ok(())
}

async fn execute_actions(
    actions: Vec<RhythmAction>,
    now_ts: i64,
    shared: &Arc<Mutex<SharedDaemonState>>,
    session_conn: Option<&zbus::Connection>,
) {
    for action in actions {
        match action {
            RhythmAction::PauseScreentime { at_ts } => {
                let mut st = shared.lock().await;
                if let Err(err) = st.tracker.pause(at_ts) {
                    tracing::warn!(error = %err, "暂停 screentime 统计失败");
                }
                let day = logical_date_for_ts(at_ts, st.config.day_start_hour());
                if let Err(err) = archive_day(st.tracker.db(), &st.paths, &st.config, day, None, false)
                {
                    tracing::warn!(date = %day, error = %err, "暂停时留档屏幕使用时间失败");
                }
            }
            RhythmAction::ResumeScreentime => {
                let mut st = shared.lock().await;
                if let Err(err) = st.tracker.resume(now_ts) {
                    tracing::warn!(error = %err, "恢复 screentime 统计失败");
                }
            }
            RhythmAction::NotifyHourly { minutes } => {
                if let Some(conn) = session_conn {
                    match send_hourly_notification(conn, minutes).await {
                        Ok(id) => {
                            let mut st = shared.lock().await;
                            st.pending_notif_ids.insert(id);
                            tracing::info!(notif_id = id, minutes, "已发送连续使用提醒通知");
                        }
                        Err(err) => {
                            tracing::warn!(error = %err, "发送桌面通知失败");
                        }
                    }
                } else {
                    tracing::warn!("未连接 session D-Bus，跳过连续使用提醒通知");
                }
            }
            RhythmAction::OpenUi { tab } => {
                tracing::info!(tab = tab.as_str(), "解锁触发打开 UI");
                spawn_ui(tab, true);
            }
        }
    }
}

async fn handle_ipc_conn(stream: UnixStream, shared: Arc<Mutex<SharedDaemonState>>) -> Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut line = String::new();
    BufReader::new(reader).read_line(&mut line).await?;
    let req: DaemonRequest = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(err) => {
            let mut out = serde_json::to_string(&DaemonResponse::err(format!("无效请求: {err}")))?;
            out.push('\n');
            writer.write_all(out.as_bytes()).await?;
            return Ok(());
        }
    };

    let now_ts = Local::now().timestamp();
    let resp = match req {
        DaemonRequest::Ping => DaemonResponse::ok_msg("pong"),
        DaemonRequest::Status => {
            let st = shared.lock().await;
            DaemonResponse {
                ok: true,
                message: Some("running".to_string()),
                tab: None,
                locked: st.rhythm.is_locked(),
                active_seconds: st.rhythm.active_seconds(),
                live_session: st.tracker.live_session(now_ts),
            }
        }
        DaemonRequest::Unlock { bypass_cooldown } => {
            let tab = {
                let mut st = shared.lock().await;
                let planned =
                    is_today_planned(&st.config.resolved_trails_dir(), st.config.day_start_hour());
                st.rhythm.on_manual_unlock(now_ts, planned, bypass_cooldown)
            };
            if let Some(tab) = tab {
                spawn_ui(tab, true);
                DaemonResponse {
                    ok: true,
                    message: Some(format!("已触发解锁并打开 {} 页", tab.as_str())),
                    tab: Some(tab),
                    locked: false,
                    active_seconds: 0,
                    live_session: None,
                }
            } else {
                DaemonResponse::ok_msg("处于解锁冷却期内，跳过弹窗")
            }
        }
        DaemonRequest::Open { tab } => {
            spawn_ui(tab, false);
            DaemonResponse {
                ok: true,
                message: Some(format!("已请求打开 {} 页", tab.as_str())),
                tab: Some(tab),
                locked: false,
                active_seconds: 0,
                live_session: None,
            }
        }
    };

    let mut out = serde_json::to_string(&resp)?;
    out.push('\n');
    writer.write_all(out.as_bytes()).await?;
    writer.flush().await?;
    Ok(())
}

pub fn is_today_planned(trails_dir: &Path, day_start_hour: u32) -> bool {
    let today = logical_today(day_start_hour);
    if let Ok(Some(daily)) = DailyFile::load_if_exists(trails_dir, today) {
        return daily.is_planned();
    }
    false
}

fn spawn_ui(tab: Tab, fullscreen: bool) {
    let exe = std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("reminder"));
    let mut cmd = tokio::process::Command::new(exe);
    cmd.arg("open").arg("--tab").arg(tab.as_str());
    if fullscreen {
        cmd.arg("--fullscreen");
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::inherit());
    match cmd.spawn() {
        Ok(mut child) => {
            tokio::spawn(async move {
                let _ = child.wait().await;
            });
        }
        Err(err) => {
            tracing::warn!(error = %err, "拉起 reminder open 失败");
        }
    }
}

/// 扫描 /proc 检测当前用户的 swaylock（兼容 NixOS 包装名 `.swaylock-wrapped`）。
pub fn is_swaylock_running(current_uid: u32) -> bool {
    let Ok(entries) = fs::read_dir("/proc") else {
        return false;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if !name_str.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let dir = entry.path();
        let Ok(comm) = fs::read_to_string(dir.join("comm")) else {
            continue;
        };
        let comm = comm.trim();
        if comm != "swaylock" && !comm.starts_with(".swaylock-wrapp") {
            continue;
        }
        if let Ok(status) = fs::read_to_string(dir.join("status")) {
            let uid_ok = status
                .lines()
                .find_map(|l| l.strip_prefix("Uid:\t"))
                .and_then(|rest| rest.split_whitespace().next())
                .and_then(|u| u.parse::<u32>().ok())
                .map(|uid| uid == current_uid)
                .unwrap_or(false);
            if uid_ok {
                return true;
            }
        }
    }
    false
}

async fn run_login1_sleep_watcher(tx: mpsc::UnboundedSender<bool>) {
    let mut backoff_secs = 1u64;
    loop {
        if tx.is_closed() {
            return;
        }
        match watch_login1_once(&tx).await {
            Ok(()) => {
                if tx.is_closed() {
                    return;
                }
                tracing::info!("login1 PrepareForSleep 监听已断开，准备重连");
                backoff_secs = 1;
            }
            Err(err) => {
                tracing::warn!(error = %err, retry_in = backoff_secs, "login1 休眠监听异常，稍后重试");
            }
        }
        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
        backoff_secs = (backoff_secs * 2).min(30);
    }
}

async fn watch_login1_once(tx: &mpsc::UnboundedSender<bool>) -> Result<()> {
    let conn = zbus::Connection::system()
        .await
        .context("连接 D-Bus system bus 失败")?;
    let proxy = zbus::Proxy::new(
        &conn,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await
    .context("创建 login1 proxy 失败")?;
    let mut stream = proxy
        .receive_signal("PrepareForSleep")
        .await
        .context("订阅 PrepareForSleep 失败")?;
    while let Some(msg) = stream.next().await {
        if let Ok(sleeping) = msg.body().deserialize::<bool>() {
            if tx.send(sleeping).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}

async fn run_notification_listener(conn: zbus::Connection, tx: mpsc::UnboundedSender<NotifyEvent>) {
    let mut backoff_secs = 1u64;
    loop {
        if tx.is_closed() {
            return;
        }
        match listen_notifications_once(&conn, &tx).await {
            Ok(()) => {
                if tx.is_closed() {
                    return;
                }
                tracing::info!("Notifications 信号流已断开，准备重连");
                backoff_secs = 1;
            }
            Err(err) => {
                tracing::warn!(error = %err, retry_in = backoff_secs, "订阅桌面通知回调失败，稍后重试");
            }
        }
        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;
        backoff_secs = (backoff_secs * 2).min(30);
    }
}

async fn listen_notifications_once(
    conn: &zbus::Connection,
    tx: &mpsc::UnboundedSender<NotifyEvent>,
) -> Result<()> {
    let proxy = zbus::Proxy::new(
        conn,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .await
    .context("创建 Notifications proxy 失败")?;
    let mut action_stream = proxy
        .receive_signal("ActionInvoked")
        .await
        .context("订阅 ActionInvoked 失败")?;
    let mut closed_stream = proxy
        .receive_signal("NotificationClosed")
        .await
        .context("订阅 NotificationClosed 失败")?;

    loop {
        tokio::select! {
            Some(msg) = action_stream.next() => {
                if let Ok((id, action_key)) = msg.body().deserialize::<(u32, String)>() {
                    if tx.send(NotifyEvent::ActionInvoked { id, action_key }).is_err() {
                        return Ok(());
                    }
                }
            }
            Some(msg) = closed_stream.next() => {
                if let Ok((id, _reason)) = msg.body().deserialize::<(u32, u32)>() {
                    if tx.send(NotifyEvent::Closed { id }).is_err() {
                        return Ok(());
                    }
                }
            }
            else => return Ok(()),
        }
    }
}

async fn send_hourly_notification(conn: &zbus::Connection, minutes: u64) -> Result<u32> {
    let summary = format!("已连续使用 {minutes} 分钟");
    let body = "起来活动一下，点击打开检视今日节奏、任务与国策树";
    let actions = vec!["default", "打开检视"];
    let hints: HashMap<&str, Value<'_>> = HashMap::new();
    let reply = conn
        .call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &("reminder", 0u32, "", summary.as_str(), body, actions, hints, 0i32),
        )
        .await
        .context("调用 org.freedesktop.Notifications.Notify 失败")?;
    let id: u32 = reply.body().deserialize().context("解析通知 ID 失败")?;
    Ok(id)
}
