mod config;
mod daemon;
mod ipc;
mod logic;
mod niri;
mod screentime;
mod trails;
mod ui;

use anyhow::{Context, Result};
use chrono::NaiveDate;
use clap::{Parser, Subcommand, ValueEnum};

use crate::config::AppPaths;
use crate::ipc::{send_daemon_request_sync, DaemonRequest};
use crate::logic::Tab;
use crate::screentime::{
    archive_day, format_duration_compact, load_day_summary, logical_today, ScreentimeDb,
};
use crate::trails::{DailyFile, RoutinesFile};

#[derive(Parser)]
#[command(
    name = "reminder",
    version,
    about = "轻量级桌面节律与屏幕使用时间工具 (Niri + GTK4)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 启动后台守护进程（采集 Niri 屏幕时间、锁屏/休眠感知、整点提醒与 IPC）
    Daemon,
    /// 打开居中浮窗界面
    Open {
        /// 初始打开的标签页
        #[arg(long, value_enum, default_value_t = TabArg::Check)]
        tab: TabArg,
        /// 若窗口已打开则直接关闭收回
        #[arg(long)]
        toggle: bool,
        /// 若窗口已在同一标签页打开则关闭，否则切到该标签页
        #[arg(long)]
        toggle_same_tab: bool,
        /// 以全屏遮罩背景方式启动（核心卡片保持 680x760 居中，供锁屏/开机等被动触发使用）
        #[arg(long)]
        fullscreen: bool,
    },
    /// 输出指定日期（默认今天）的屏幕使用时间、聚焦任务与日常完成度
    Status {
        /// 查询指定逻辑日期（格式 YYYY-MM-DD，默认今天）
        #[arg(long)]
        date: Option<String>,
        /// 以 JSON 格式输出
        #[arg(long)]
        json: bool,
    },
    /// 将屏幕使用时间导出留档至 archive/*.json 与 trails/daily/YYYY-MM-DD.md
    Archive {
        /// 仅留档指定逻辑日期（格式 YYYY-MM-DD）
        #[arg(long)]
        date: Option<String>,
        /// 补全留档 SQLite 中已有的全部历史逻辑日
        #[arg(long)]
        all: bool,
    },
    /// 手动触发一次解锁逻辑（便于验证）
    Unlock {
        /// 遵守解锁冷却时间（默认手动触发忽略冷却）
        #[arg(long)]
        respect_cooldown: bool,
    },
    /// 校验内置 GTK4 Everforest CSS 是否存在解析错误
    ValidateCss,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum TabArg {
    Plan,
    Check,
    Record,
}

impl From<TabArg> for Tab {
    fn from(value: TabArg) -> Self {
        match value {
            TabArg::Plan => Tab::Plan,
            TabArg::Check => Tab::Check,
            TabArg::Record => Tab::Record,
        }
    }
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();
    let paths = AppPaths::resolve()?;
    let config = paths.load_or_create_config()?;

    match cli.command {
        Commands::Daemon => {
            let rt = tokio::runtime::Runtime::new()?;
            rt.block_on(daemon::run_daemon(paths, config))
        }
        Commands::Open {
            tab,
            toggle,
            toggle_same_tab,
            fullscreen,
        } => {
            let mode = if toggle {
                ui::OpenMode::ToggleAny
            } else if toggle_same_tab {
                ui::OpenMode::ToggleSameTab
            } else {
                ui::OpenMode::Focus
            };
            ui::run_ui(paths, config, tab.into(), mode, fullscreen)
        }
        Commands::Status { date, json } => run_status(&paths, &config, date.as_deref(), json),
        Commands::Archive { date, all } => run_archive(&paths, &config, date.as_deref(), all),
        Commands::Unlock { respect_cooldown } => run_unlock(&paths, &config, !respect_cooldown),
        Commands::ValidateCss => {
            let errs = ui::validate_css()?;
            if errs.is_empty() {
                println!("CSS OK: no parsing errors");
                Ok(())
            } else {
                for e in &errs {
                    eprintln!("CSS ERROR: {e}");
                }
                anyhow::bail!("CSS 校验失败，共 {} 处错误", errs.len())
            }
        }
    }
}

fn parse_date_arg(date_str: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d")
        .with_context(|| format!("日期格式无效：{date_str}，请使用 YYYY-MM-DD"))
}

fn run_status(
    paths: &AppPaths,
    config: &config::Config,
    date_arg: Option<&str>,
    as_json: bool,
) -> Result<()> {
    let day_start_hour = config.day_start_hour();
    let today = logical_today(day_start_hour);
    let target_date = match date_arg {
        Some(s) => parse_date_arg(s)?,
        None => today,
    };
    let is_today = target_date == today;
    let daemon_resp = send_daemon_request_sync(&paths.daemon_sock, &DaemonRequest::Status).ok();
    let live = if is_today {
        daemon_resp.as_ref().and_then(|r| r.live_session.clone())
    } else {
        None
    };

    let db = ScreentimeDb::open_readonly(&paths.screentime_db)?.or_else(|| {
        ScreentimeDb::open(&paths.screentime_db).ok()
    });
    let summary = load_day_summary(db.as_ref(), paths, target_date, day_start_hour, live.as_ref());

    let trails_dir = config.resolved_trails_dir();
    let routines_def = RoutinesFile::load(&trails_dir)
        .map(|r| r.items)
        .unwrap_or_default();
    let daily = DailyFile::load_if_exists(&trails_dir, target_date)?;

    let (focus_done, focus_total, routine_done, routine_total) = if let Some(d) = daily {
        let f = d.focus_items();
        let r = d.routine_items();
        (
            f.iter().filter(|t| t.checked).count(),
            f.len(),
            r.iter().filter(|t| t.checked).count(),
            r.len(),
        )
    } else {
        (0, 0, 0, routines_def.len())
    };

    if as_json {
        let out = serde_json::json!({
            "date": summary.date,
            "daemon_running": daemon_resp.is_some(),
            "locked": daemon_resp.as_ref().map(|r| r.locked).unwrap_or(false),
            "active_cycle_seconds": daemon_resp.as_ref().map(|r| r.active_seconds).unwrap_or(0),
            "total_seconds": summary.total_seconds,
            "top_buckets": summary.buckets.iter().take(8).collect::<Vec<_>>(),
            "focus": { "done": focus_done, "total": focus_total },
            "routines": { "done": routine_done, "total": routine_total },
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }

    let daemon_state = match &daemon_resp {
        Some(r) if r.locked => "运行中 (已锁屏)",
        Some(_) => "运行中",
        None => "未运行",
    };
    println!("日期: {}  |  守护进程: {}", summary.date, daemon_state);
    println!(
        "{}: {}",
        if is_today { "今日活跃" } else { "当日活跃" },
        format_duration_compact(summary.total_seconds)
    );
    println!("今日聚焦: {focus_done}/{focus_total}  |  每日日常: {routine_done}/{routine_total}");
    if summary.buckets.is_empty() {
        println!("Top 应用: 暂无记录");
    } else {
        println!("Top 应用:");
        for b in summary.buckets.iter().take(6) {
            println!("  - {:<16} {}", b.bucket, format_duration_compact(b.seconds));
        }
    }
    Ok(())
}

fn run_archive(
    paths: &AppPaths,
    config: &config::Config,
    date_arg: Option<&str>,
    all: bool,
) -> Result<()> {
    let day_start_hour = config.day_start_hour();
    let today = logical_today(day_start_hour);
    let db = ScreentimeDb::open(&paths.screentime_db)?;
    let daemon_live = send_daemon_request_sync(&paths.daemon_sock, &DaemonRequest::Status)
        .ok()
        .and_then(|r| r.live_session);

    let dates: Vec<NaiveDate> = if all {
        let mut ds = db.distinct_logical_dates(day_start_hour)?;
        if !ds.contains(&today) && daemon_live.is_some() {
            ds.push(today);
        }
        ds
    } else if let Some(s) = date_arg {
        vec![parse_date_arg(s)?]
    } else {
        vec![today]
    };

    if dates.is_empty() {
        println!("无可留档的屏幕使用时间记录");
        return Ok(());
    }

    let mut archived_count = 0usize;
    for d in dates {
        let live = if d == today {
            daemon_live.as_ref()
        } else {
            None
        };
        let create_daily = d < today || date_arg.is_some();
        if archive_day(&db, paths, config, d, live, create_daily)? {
            archived_count += 1;
            println!(
                "已留档 {} -> {}",
                d.format("%Y-%m-%d"),
                paths.archive_dir.join(format!("{}.json", d.format("%Y-%m-%d"))).display()
            );
        } else {
            println!("跳过 {}（当日无活跃时长）", d.format("%Y-%m-%d"));
        }
    }
    println!("留档完成，共更新 {archived_count} 天");
    Ok(())
}

fn run_unlock(paths: &AppPaths, config: &config::Config, bypass_cooldown: bool) -> Result<()> {
    match send_daemon_request_sync(
        &paths.daemon_sock,
        &DaemonRequest::Unlock { bypass_cooldown },
    ) {
        Ok(resp) => {
            if let Some(msg) = resp.message {
                println!("{msg}");
            }
            Ok(())
        }
        Err(_) => {
            // 守护进程未运行时的本地兜底：按今日是否已规划直接拉起界面
            let planned =
                daemon::is_today_planned(&config.resolved_trails_dir(), config.day_start_hour());
            let tab = if planned { Tab::Check } else { Tab::Plan };
            println!("守护进程未运行，直接打开 {} 页", tab.as_str());
            ui::run_ui(paths.clone(), config.clone(), tab, ui::OpenMode::Focus, true)
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;
    use tempfile::TempDir;

    use crate::config::Config;
    use crate::logic::{is_sleep_jump, RhythmAction, RhythmStateMachine, Tab};
    use crate::niri::NiriWindowState;
    use crate::screentime::{
        local_day_start_ts, local_midnight_ts, logical_date_for_ts, split_interval_by_local_day,
        ActiveSessionTracker, ActiveWindow, LiveSession, ScreentimeDb,
    };
    use crate::trails::{
        previous_day_incomplete_focus, DailyFile, EventsFile, PoliciesFile, RoutinesFile,
    };

    #[test]
    fn events_parse_add_check_lossless() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("events.md");
        let raw = "# 事件池\n\n> 顶部说明\n\n## 进行中\n\n### 回家\n- [ ] 订票\n- [ ] 眼镜\n\n## 待确认\n- [x] 旧事项\n";
        std::fs::write(&path, raw).unwrap();

        let mut ev = EventsFile::load(dir.path()).unwrap();
        let inc = ev.incomplete_items();
        assert_eq!(inc.len(), 2);
        assert_eq!(inc[0].section, "进行中 / 回家");
        assert_eq!(inc[0].text, "订票");

        ev.set_checked(inc[0].line_index, true);
        ev.edit_item(inc[1].line_index, "配新眼镜");
        ev.add_item(Some("进行中"), "买耳机");
        ev.save().unwrap();

        let reloaded = std::fs::read_to_string(&path).unwrap();
        assert!(reloaded.contains("> 顶部说明"));
        assert!(reloaded.contains("- [x] 订票"));
        assert!(reloaded.contains("- [ ] 配新眼镜"));
        assert!(!reloaded.contains("- [ ] 眼镜"));
        assert!(reloaded.contains("- [ ] 买耳机"));
        assert!(reloaded.contains("- [x] 旧事项"));
        // 应插在 `### 回家` 子标题之前，而不是混进 `### 回家` 下
        let buy_pos = reloaded.find("- [ ] 买耳机").unwrap();
        let home_pos = reloaded.find("### 回家").unwrap();
        assert!(buy_pos < home_pos);

        // 删除条目测试
        let mut ev2 = EventsFile::load(dir.path()).unwrap();
        let buy_line = ev2
            .incomplete_items()
            .into_iter()
            .find(|i| i.text == "买耳机")
            .unwrap()
            .line_index;
        assert!(ev2.remove_item(buy_line));
        ev2.save().unwrap();
        let reloaded2 = std::fs::read_to_string(&path).unwrap();
        assert!(!reloaded2.contains("买耳机"));
        assert!(reloaded2.contains("- [ ] 配新眼镜"));

        // 编辑/新建/删除事件池分组标题
        let hs = ev2.headings();
        assert!(ev2.edit_heading_by_line(hs[0].line_index, "进行中（改）"));
        assert!(ev2.add_section("新分类"));
        assert!(ev2.sections().contains(&"新分类".to_string()));
        let new_h = ev2.headings().into_iter().find(|h| h.title == "新分类").unwrap();
        assert!(ev2.remove_heading_section_by_line(new_h.line_index));
        assert!(!ev2.sections().contains(&"新分类".to_string()));
    }

    #[test]
    fn policies_parse_and_cascade_prune() {
        let raw = r#"# RSIP 国策树

> 当前冻结：晚间链冻到 2026-12-26

## 晚间稳态链
- [x] **根A**
  - [x] **子A1**
    - [x] **孙A1a**
  - [x] **子A2**

## 日间启动链
- [x] **根B**
  - [x] **子B1**
"#;
        let mut pf = PoliciesFile::from_markdown("policies.md".into(), raw);
        assert_eq!(pf.freeze_status, "晚间链冻到 2026-12-26");
        assert_eq!(pf.nodes.len(), 6);

        // 取消 子A1 -> 应级联取消 孙A1a，但不影响 根A、子A2、根B、子B1
        let child_a1_line = pf.nodes[1].line_index;
        let pruned = pf.toggle_by_line(child_a1_line, false);
        assert_eq!(pruned, 2);
        assert!(pf.nodes[0].checked);
        assert!(!pf.nodes[1].checked);
        assert!(!pf.nodes[2].checked);
        assert!(pf.nodes[3].checked);
        assert!(pf.nodes[4].checked);
        assert!(pf.nodes[5].checked);

        // 勾回 子A1 -> 仅勾选 子A1，不自动勾回 孙A1a
        let checked = pf.toggle_by_line(child_a1_line, true);
        assert_eq!(checked, 1);
        assert!(pf.nodes[1].checked);
        assert!(!pf.nodes[2].checked);

        let md = pf.to_markdown();
        assert!(md.contains("  - [x] **子A1**"));
        assert!(md.contains("    - [ ] **孙A1a**"));
        assert!(md.contains("> 当前冻结：晚间链冻到 2026-12-26"));
    }

    #[test]
    fn daily_roundtrip_and_previous_incomplete() {
        let dir = TempDir::new().unwrap();
        let routines = vec!["早起不看手机".to_string(), "去图书馆".to_string()];
        let yesterday = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();

        let mut d_prev = DailyFile::load_or_create(dir.path(), yesterday, &routines).unwrap();
        d_prev.add_focus("完成报告");
        d_prev.add_focus("拿快递");
        let f_prev = d_prev.focus_items();
        d_prev.set_task_checked(f_prev[0].line_index, true);
        d_prev.save().unwrap();

        let carried = previous_day_incomplete_focus(dir.path(), today).unwrap();
        assert_eq!(carried.len(), 1);
        assert_eq!(carried[0].text, "拿快递");

        let mut d_today = DailyFile::load_or_create(dir.path(), today, &routines).unwrap();
        assert!(!d_today.is_planned());
        d_today.add_focus("拿快递");
        assert!(d_today.is_planned());

        let r_items = d_today.routine_items();
        assert_eq!(r_items.len(), 2);
        d_today.set_task_checked(r_items[0].line_index, true);

        d_today.append_record("09:15", "第一行思考\n第二行补充");
        d_today.save().unwrap();

        let reloaded = DailyFile::load_if_exists(dir.path(), today)
            .unwrap()
            .unwrap();
        assert_eq!(reloaded.focus_items().len(), 1);
        assert!(reloaded.routine_items()[0].checked);
        assert!(!reloaded.routine_items()[1].checked);
        let recs = reloaded.records();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].time.as_deref(), Some("09:15"));
        assert_eq!(recs[0].text, "第一行思考\n第二行补充");

        // 编辑与删除记录
        let mut d_del = reloaded;
        assert!(d_del.edit_record_by_index(0, Some("09:20"), "改写第一行\n改写第二行"));
        let recs2 = d_del.records();
        assert_eq!(recs2[0].time.as_deref(), Some("09:20"));
        assert_eq!(recs2[0].text, "改写第一行\n改写第二行");
        assert!(d_del.remove_record_by_index(0));
        assert!(d_del.records().is_empty());

        // 编辑与删除聚焦项
        let fi = d_del.focus_items()[0].line_index;
        assert!(d_del.edit_focus(fi, "改写后的数学题"));
        assert_eq!(d_del.focus_items()[0].text, "改写后的数学题");
        assert!(d_del.remove_focus(fi));
        assert!(!d_del.is_planned());
    }

    #[test]
    fn title_rules_and_app_aliases_classification() {
        let cfg = Config::default();
        let rules = cfg.compile_title_rules();
        assert_eq!(
            cfg.classify_bucket(&rules, "chromium-browser", "AI对抗_哔哩哔哩_bilibili - Chromium"),
            "Bilibili"
        );
        assert_eq!(
            cfg.classify_bucket(&rules, "google-chrome", "Rust tutorial - YouTube"),
            "YouTube"
        );
        assert_eq!(
            cfg.classify_bucket(&rules, "chromium-browser", "某问题 - 知乎"),
            "知乎"
        );
        assert_eq!(
            cfg.classify_bucket(&rules, "chromium-browser", "Home / X - Chromium"),
            "X"
        );
        assert_eq!(
            cfg.classify_bucket(&rules, "chromium-browser", "普通网页 - Chromium"),
            "Chromium"
        );
        assert_eq!(
            cfg.classify_bucket(&rules, "kitty", "~/dev/reminder"),
            "Terminal"
        );
        assert_eq!(
            cfg.classify_bucket(&rules, "md.obsidian.Obsidian", "events - obsidian"),
            "Obsidian"
        );
    }

    #[test]
    fn screentime_cross_day_split_and_aggregation() {
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let midnight = local_midnight_ts(d2);

        let chunks = split_interval_by_local_day(midnight - 600, midnight + 300);
        assert_eq!(chunks.len(), 2);
        assert_eq!(chunks[0], (midnight - 600, midnight));
        assert_eq!(chunks[1], (midnight, midnight + 300));

        let db = ScreentimeDb::open_in_memory().unwrap();
        db.insert_interval(
            midnight - 600,
            midnight + 300,
            "kitty",
            "~/dev",
            "Terminal",
        )
        .unwrap();
        db.insert_interval(
            midnight + 600,
            midnight + 1800,
            "chromium-browser",
            "Rust - YouTube",
            "YouTube",
        )
        .unwrap();

        let s1 = db.query_day(d1, 0, None).unwrap();
        assert_eq!(s1.total_seconds, 600);
        assert_eq!(s1.buckets[0].bucket, "Terminal");
        assert_eq!(s1.segments.len(), 1);
        assert!((s1.segments[0].end_sec_of_day - 86_400.0).abs() < 0.01);

        let live = LiveSession {
            start_ts: midnight + 1800,
            end_ts: midnight + 1920,
            app_id: "kitty".to_string(),
            title: "~/dev".to_string(),
            bucket: "Terminal".to_string(),
        };
        let s2 = db.query_day(d2, 0, Some(&live)).unwrap();
        assert_eq!(s2.total_seconds, 300 + 1200 + 120);
        assert_eq!(s2.buckets[0].bucket, "YouTube");
        assert_eq!(s2.buckets[0].seconds, 1200);
        assert_eq!(s2.buckets[1].bucket, "Terminal");
        assert_eq!(s2.buckets[1].seconds, 420);
        assert_eq!(s2.segments.len(), 3);
    }

    #[test]
    fn logical_day_starts_at_six_am() {
        let d1 = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let d1_06 = local_day_start_ts(d1, 6);
        let d2_00 = local_midnight_ts(d2);
        let d2_06 = local_day_start_ts(d2, 6);

        // 05:59 仍归前一天；06:00 归当天；次日 01:30 归当天
        assert_eq!(logical_date_for_ts(d1_06 - 60, 6), NaiveDate::from_ymd_opt(2026, 12, 23).unwrap());
        assert_eq!(logical_date_for_ts(d1_06, 6), d1);
        assert_eq!(logical_date_for_ts(d2_00 + 5400, 6), d1);
        assert_eq!(logical_date_for_ts(d2_06, 6), d2);

        let db = ScreentimeDb::open_in_memory().unwrap();
        // 次日 01:00 -> 01:30 应计入 d1 的逻辑天（偏移 19h -> 19.5h）
        db.insert_interval(d2_00 + 3600, d2_00 + 5400, "kitty", "late night", "Terminal")
            .unwrap();
        let s1 = db.query_day(d1, 6, None).unwrap();
        assert_eq!(s1.total_seconds, 1800);
        assert_eq!(s1.segments.len(), 1);
        assert!((s1.segments[0].start_sec_of_day - 19.0 * 3600.0).abs() < 1.0);
        assert!((s1.segments[0].end_sec_of_day - 19.5 * 3600.0).abs() < 1.0);

        let s2 = db.query_day(d2, 6, None).unwrap();
        assert_eq!(s2.total_seconds, 0);
    }

    #[test]
    fn tracker_flushes_and_pauses_cleanly() {
        let cfg = Config::default();
        let db = ScreentimeDb::open_in_memory().unwrap();
        let mut tracker = ActiveSessionTracker::new(db, cfg);
        let d = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let t0 = local_midnight_ts(d) + 3600;

        tracker
            .set_focus(
                Some(ActiveWindow {
                    app_id: "kitty".into(),
                    title: "cargo test".into(),
                }),
                t0,
            )
            .unwrap();
        tracker.flush(t0 + 15).unwrap();
        tracker.flush(t0 + 60).unwrap();
        tracker.pause(t0 + 90).unwrap();
        // 锁屏期间不应累计
        let s = tracker.db().query_day(d, 0, None).unwrap();
        assert_eq!(s.total_seconds, 90);
        assert_eq!(s.segments.len(), 1);
    }

    #[test]
    fn niri_event_state_tracks_focus_and_title_change() {
        let mut st = NiriWindowState::default();
        let e1 = r#"{"WindowsChanged":{"windows":[{"id":1,"app_id":"kitty","title":"shell","is_focused":true},{"id":2,"app_id":"chromium-browser","title":"Home","is_focused":false}]}}"#;
        let ch = st.apply_event_line(e1).unwrap().unwrap();
        assert_eq!(ch.app_id, "kitty");

        let e2 = r#"{"WindowFocusChanged":{"id":2}}"#;
        let ch2 = st.apply_event_line(e2).unwrap().unwrap();
        assert_eq!(ch2.app_id, "chromium-browser");
        assert_eq!(ch2.title, "Home");

        let e3 = r#"{"WindowOpenedOrChanged":{"window":{"id":2,"app_id":"chromium-browser","title":"bilibili video","is_focused":true}}}"#;
        let ch3 = st.apply_event_line(e3).unwrap().unwrap();
        assert_eq!(ch3.title, "bilibili video");

        let e4 = r#"{"WindowClosed":{"id":2}}"#;
        let ch4 = st.apply_event_line(e4).unwrap();
        assert!(ch4.is_none());
    }

    #[test]
    fn rhythm_state_machine_unlock_cooldown_and_hourly() {
        let mut sm = RhythmStateMachine::new(60, 30);

        // 活跃 59m59s 不触发提醒
        assert!(sm.on_tick(3599).is_empty());
        // 再过 1s 触发整点提醒并清零
        assert_eq!(sm.on_tick(1), vec![RhythmAction::NotifyHourly { minutes: 60 }]);
        assert_eq!(sm.active_seconds(), 0);

        // 锁屏暂停并清零计时
        sm.on_tick(1200);
        let lock_acts = sm.on_lock_changed(true, 100, false);
        assert_eq!(lock_acts, vec![RhythmAction::PauseScreentime { at_ts: 100 }]);
        assert_eq!(sm.active_seconds(), 0);
        assert!(sm.on_tick(4000).is_empty());

        // 解锁且今日未规划 -> 打开 Plan
        let unlock1 = sm.on_lock_changed(false, 200, false);
        assert_eq!(
            unlock1,
            vec![
                RhythmAction::ResumeScreentime,
                RhythmAction::OpenUi { tab: Tab::Plan }
            ]
        );

        // 冷却期内再次锁/解锁 -> 仅恢复统计，不重复弹窗
        sm.on_lock_changed(true, 210, true);
        let unlock2 = sm.on_lock_changed(false, 215, true);
        assert_eq!(unlock2, vec![RhythmAction::ResumeScreentime]);

        // 过冷却期且已规划 -> 打开 Check
        sm.on_lock_changed(true, 250, true);
        let unlock3 = sm.on_lock_changed(false, 260, true);
        assert_eq!(
            unlock3,
            vec![
                RhythmAction::ResumeScreentime,
                RhythmAction::OpenUi { tab: Tab::Check }
            ]
        );

        // 休眠时钟跳变检测：必须使用跳变前的 prev_wall 暂停统计，不把休眠时长算作活跃时间
        assert!(is_sleep_jump(60, 1));
        assert!(!is_sleep_jump(2, 1));
        let jump_acts = sm.on_resume_after_clock_jump(300, 3900, true);
        assert_eq!(
            jump_acts,
            vec![
                RhythmAction::PauseScreentime { at_ts: 300 },
                RhythmAction::ResumeScreentime,
                RhythmAction::OpenUi { tab: Tab::Check }
            ]
        );
    }

    #[test]
    fn routines_and_policies_edit_mode_mutations() {
        let dir = TempDir::new().unwrap();
        let mut rf = RoutinesFile::load(dir.path()).unwrap();
        assert_eq!(rf.items.len(), 3);
        assert!(rf.add_item("晚上拉伸 5 分钟"));
        assert!(!rf.add_item("晚上拉伸 5 分钟"));
        assert!(rf.edit_item_by_text("晚上拉伸 5 分钟", "睡前拉伸 10 分钟"));
        rf.save().unwrap();

        let rf2 = RoutinesFile::load(dir.path()).unwrap();
        assert!(rf2.items.contains(&"睡前拉伸 10 分钟".to_string()));
        let mut rf3 = rf2;
        assert!(rf3.remove_item_by_text("睡前拉伸 10 分钟"));
        rf3.save().unwrap();
        assert_eq!(RoutinesFile::load(dir.path()).unwrap().items.len(), 3);

        // Policies: freeze / add_root / add_child / edit / remove_subtree
        let raw = "# RSIP 国策树\n\n> 当前冻结：无\n\n## 晚间稳态链\n- [x] 根A\n  - [ ] 子A1\n";
        let mut pf = PoliciesFile::from_markdown(dir.path().join("policies.md"), raw);
        pf.set_freeze_status("晚间链冻到 12-26");
        assert_eq!(pf.freeze_status, "晚间链冻到 12-26");

        let root_a_line = pf.nodes[0].line_index;
        assert!(pf.add_child_by_line(root_a_line, "子A2"));
        assert_eq!(pf.nodes.len(), 3);
        assert_eq!(pf.nodes[2].text, "子A2");
        assert_eq!(pf.nodes[2].depth, 1);

        let a2_line = pf.nodes[2].line_index;
        assert!(pf.edit_node_by_line(a2_line, "子A2改"));
        assert_eq!(pf.nodes[2].text, "子A2改");

        assert!(pf.add_root_in_section(Some("日间启动链"), "根B"));
        assert_eq!(pf.nodes.len(), 4);
        assert_eq!(pf.nodes[3].section, "日间启动链");

        // 删除根A 应连同子A1、子A2改 一起移除
        let root_a_line2 = pf.nodes[0].line_index;
        assert_eq!(pf.remove_subtree_by_line(root_a_line2), 3);
        assert_eq!(pf.nodes.len(), 1);
        assert_eq!(pf.nodes[0].text, "根B");

        // 修改国策链标题、新建链、删除链
        let sec_line = pf.sections_meta[0].line_index;
        assert!(pf.edit_section_by_line(sec_line, "晚间链（已改名）"));
        assert_eq!(pf.sections_meta[0].title, "晚间链（已改名）");
        assert!(pf.add_section("学习专注链"));
        assert!(pf.sections().contains(&"学习专注链".to_string()));
        let new_sec_line = pf.sections_meta.last().unwrap().line_index;
        assert!(pf.remove_section_by_line(new_sec_line));
        assert!(!pf.sections().contains(&"学习专注链".to_string()));
    }

    #[test]
    fn daily_screentime_section_and_archive_fallback() {
        let dir = TempDir::new().unwrap();
        let trails_dir = dir.path().join("trails");
        let state_dir = dir.path().join("state");
        let paths = crate::config::AppPaths {
            config_path: dir.path().join("config.toml"),
            state_dir: state_dir.clone(),
            archive_dir: state_dir.join("archive"),
            screentime_db: state_dir.join("screentime.db"),
            ui_state_path: state_dir.join("ui_state.json"),
            daemon_sock: state_dir.join("daemon.sock"),
            ui_sock: state_dir.join("ui.sock"),
        };
        let cfg = Config {
            trails_dir: trails_dir.to_string_lossy().to_string(),
            day_start_hour: 6,
            ..Default::default()
        };

        let date = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        let mut daily = DailyFile::load_or_create(&trails_dir, date, &["喝水".into()]).unwrap();
        daily.add_focus("写代码");
        daily.append_record("21:00", "测试记录");
        daily.save().unwrap();

        let db = ScreentimeDb::open(&paths.screentime_db).unwrap();
        let day_start = local_day_start_ts(date, 6);
        db.insert_interval(day_start + 3600, day_start + 5400, "kitty", "zsh", "Kitty")
            .unwrap();
        db.insert_interval(
            day_start + 5400,
            day_start + 6000,
            "chromium",
            "Rust docs",
            "Chromium",
        )
        .unwrap();

        // 归档一次 + 幂等再归档一次
        assert!(crate::screentime::archive_day(&db, &paths, &cfg, date, None, true).unwrap());
        assert!(crate::screentime::archive_day(&db, &paths, &cfg, date, None, true).unwrap());

        let md = std::fs::read_to_string(trails_dir.join("daily/2026-12-24.md")).unwrap();
        assert_eq!(md.matches("## 屏幕使用时间").count(), 1);
        assert!(md.contains("总活跃时长：40m（06:00 → 次日 06:00）"));
        assert!(md.contains("- Kitty：30m (75%)"));
        assert!(md.contains("- Chromium：10m (25%)"));
        assert!(md.contains("- 21:00 测试记录"));

        // 即使没有 SQLite（传入 None），load_day_summary 也能回退读取 JSON 留档
        let fallback = crate::screentime::load_day_summary(None, &paths, date, 6, None);
        assert_eq!(fallback.date, "2026-12-24");
        assert_eq!(fallback.total_seconds, 2400);
        assert_eq!(fallback.buckets.len(), 2);
        assert_eq!(fallback.segments.len(), 2);

        // distinct_logical_dates 能正确识别 06:00 边界
        let dates = db.distinct_logical_dates(6).unwrap();
        assert_eq!(dates, vec![date]);
    }
}
