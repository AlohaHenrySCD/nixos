use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixListener;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
use chrono::{Local, NaiveDate};
use gtk4::gdk;
use gtk4::gio::ApplicationFlags;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, CssProvider,
    DrawingArea, DropDown, Entry, EventControllerFocus, EventControllerKey,
    EventControllerScroll, EventControllerScrollFlags, Image, Label, Orientation,
    PropagationPhase, ScrolledWindow, Separator, Stack, StringList, TextView, WrapMode,
};

use crate::config::{AppPaths, Config, UiState};
use crate::ipc::{
    send_daemon_request_sync_timeout, try_send_ui_command, DaemonRequest, UiCommand,
};
use crate::logic::Tab;
use crate::screentime::{
    format_duration_compact, load_day_summary, logical_day_bounds, logical_today, DaySummary,
    ScreentimeDb, TimelineSegment,
};
use crate::trails::{
    previous_day_incomplete_focus, DailyFile, EventsFile, PoliciesFile, RoutinesFile,
};

pub const EVERFOREST_CSS: &str = r#"
@define-color bg_dim #232a2e;
@define-color bg #2d353b;
@define-color bg_alt #343f44;
@define-color bg2 #3d484d;
@define-color bg_deep #262d32;
@define-color fg #d3c6aa;
@define-color muted #859289;
@define-color border #7a8478;
@define-color green #a7c080;
@define-color aqua #83c092;
@define-color blue #7fbbb3;
@define-color yellow #dbbc7f;
@define-color orange #e69875;
@define-color purple #d699b6;
@define-color red #e67e80;

* {
  font-family: "JetBrains Sans", "LXGW WenKai GB Screen", "JetBrainsMono Nerd Font Propo", sans-serif;
}

window.reminder-window {
  background-color: @bg;
  color: @fg;
  font-size: 15px;
}

window.reminder-window.fullscreen-backdrop {
  background-color: @bg_dim;
}

.backdrop-box {
  background-color: transparent;
}

window.reminder-window.fullscreen-backdrop .backdrop-box {
  background-color: @bg_dim;
}

.root-box {
  background-color: @bg;
  padding: 14px 16px 14px 16px;
}

.root-box.fullscreen-panel {
  border: 1px solid alpha(@border, 0.45);
  border-radius: 14px;
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.42);
}

.tab-bar {
  background-color: @bg_alt;
  border: 1px solid alpha(@border, 0.35);
  border-radius: 10px;
  padding: 4px;
}

button.tab-btn {
  background: transparent;
  color: @muted;
  border: none;
  border-radius: 7px;
  padding: 7px 16px;
  font-size: 15px;
  font-weight: 600;
  box-shadow: none;
  min-height: 32px;
}

button.tab-btn:hover {
  background-color: alpha(@bg2, 0.7);
  color: @fg;
}

button.tab-btn.active {
  background-color: @green;
  color: @bg;
}

.header-meta {
  color: @muted;
  font-size: 14px;
  font-weight: 600;
  padding-right: 6px;
}

.card {
  background-color: @bg_alt;
  border: 1px solid alpha(@border, 0.28);
  border-radius: 10px;
  padding: 13px 15px;
}

.section-header-btn {
  background: transparent;
  border: none;
  box-shadow: none;
  padding: 3px 4px;
  color: @fg;
}

.section-header-btn:hover {
  background-color: alpha(@bg2, 0.45);
  border-radius: 6px;
}

.section-title {
  color: @fg;
  font-size: 16px;
  font-weight: 700;
}

.section-badge {
  color: @muted;
  font-size: 14px;
  font-weight: 600;
}

.section-chevron {
  color: @aqua;
  -gtk-icon-size: 22px;
  min-width: 22px;
  min-height: 22px;
}

.tree-branch {
  font-family: "JetBrainsMono Nerd Font Propo", monospace;
  color: @muted;
  font-size: 18px;
  font-weight: 700;
  margin-right: 2px;
}

.subsection-title {
  color: @aqua;
  font-size: 14px;
  font-weight: 700;
  margin-top: 6px;
  margin-bottom: 2px;
}

.subsection-title.warn {
  color: @yellow;
}

.hero-time {
  color: @green;
  font-size: 26px;
  font-weight: 700;
}

.muted-label {
  color: @muted;
  font-size: 13.5px;
}

.empty-hint {
  color: @muted;
  font-size: 14px;
  padding: 6px 2px;
}

.freeze-banner {
  background-color: @bg2;
  border: 1px solid alpha(@border, 0.35);
  border-radius: 7px;
  padding: 7px 11px;
  color: @muted;
  font-size: 14px;
}

.freeze-banner.active {
  border-color: alpha(@yellow, 0.75);
  color: @yellow;
}

.prune-hint {
  color: @yellow;
  font-size: 13.5px;
}

.item-row {
  padding: 4px 3px;
  border-radius: 6px;
}

.item-row:hover {
  background-color: alpha(@bg2, 0.42);
}

.item-done label {
  color: @muted;
}

.policy-row {
  padding: 3px 2px;
  border-radius: 5px;
}

.policy-row:hover {
  background-color: alpha(@bg2, 0.38);
}

.policy-section-title {
  color: @blue;
  font-size: 14px;
  font-weight: 700;
  margin-top: 8px;
  margin-bottom: 3px;
}

checkbutton {
  color: @fg;
  font-size: 15px;
}

checkbutton check {
  background-color: @bg_deep;
  border: 1px solid alpha(@border, 0.75);
  border-radius: 5px;
  min-width: 20px;
  min-height: 20px;
  -gtk-icon-size: 16px;
}

checkbutton check:checked {
  background-color: @green;
  border-color: @green;
  color: @bg;
}

entry, textview {
  background-color: @bg_deep;
  color: @fg;
  border: 1px solid alpha(@border, 0.45);
  border-radius: 7px;
  font-size: 15px;
}

entry {
  padding: 6px 10px;
  min-height: 34px;
}

entry:focus-within, textview:focus-within {
  border-color: @green;
}

entry.inline-edit {
  background-color: alpha(@bg_deep, 0.72);
  border: 1px solid alpha(@border, 0.32);
  border-radius: 6px;
  padding: 3px 9px;
  min-height: 30px;
  font-size: 15px;
}

entry.inline-edit:hover {
  border-color: alpha(@border, 0.6);
}

entry.inline-edit:focus-within {
  background-color: @bg_deep;
  border-color: @green;
}

entry.inline-heading-edit {
  background-color: alpha(@bg_deep, 0.55);
  color: @blue;
  border: 1px solid alpha(@blue, 0.35);
  border-radius: 6px;
  padding: 3px 9px;
  min-height: 32px;
  font-size: 15px;
  font-weight: 700;
}

entry.inline-heading-edit:focus-within {
  background-color: @bg_deep;
  border-color: @blue;
}

textview.inline-record-edit {
  background-color: alpha(@bg_deep, 0.72);
  border: 1px solid alpha(@border, 0.35);
  border-radius: 6px;
  padding: 6px 8px;
  font-size: 15px;
}

textview.inline-record-edit:focus-within {
  background-color: @bg_deep;
  border-color: @green;
}

entry.inline-time-edit {
  background-color: alpha(@bg_deep, 0.65);
  color: @blue;
  border: 1px solid alpha(@blue, 0.35);
  border-radius: 6px;
  padding: 2px 6px;
  min-height: 28px;
  font-size: 13.5px;
  font-weight: 700;
}

textview {
  padding: 9px 11px;
}

textview text {
  background-color: transparent;
  color: @fg;
}

dropdown > button {
  background-color: @bg2;
  color: @fg;
  border: 1px solid alpha(@border, 0.45);
  border-radius: 7px;
  padding: 5px 10px;
  box-shadow: none;
  font-size: 14px;
}

button.action-btn {
  background-color: @bg2;
  color: @fg;
  border: 1px solid alpha(@border, 0.45);
  border-radius: 7px;
  padding: 5px 12px;
  font-size: 14px;
  font-weight: 600;
  box-shadow: none;
  min-height: 30px;
}

button.action-btn:hover {
  border-color: @aqua;
  color: @aqua;
}

button.primary-btn {
  background-color: @green;
  color: @bg;
  border: none;
  border-radius: 8px;
  padding: 8px 20px;
  font-size: 15px;
  font-weight: 700;
  box-shadow: none;
  min-height: 36px;
}

button.primary-btn:hover {
  background-color: @aqua;
}

button.icon-subtle-btn {
  background: transparent;
  color: @muted;
  border: none;
  border-radius: 6px;
  padding: 4px 6px;
  font-size: 15px;
  -gtk-icon-size: 18px;
  box-shadow: none;
  min-width: 32px;
  min-height: 32px;
}

button.icon-subtle-btn:hover {
  color: @aqua;
  background-color: alpha(@aqua, 0.14);
}

button.icon-danger-btn {
  background: transparent;
  color: @muted;
  border: none;
  border-radius: 6px;
  padding: 4px 6px;
  font-size: 15px;
  -gtk-icon-size: 18px;
  box-shadow: none;
  min-width: 32px;
  min-height: 32px;
}

button.icon-danger-btn:hover {
  color: @red;
  background-color: alpha(@red, 0.14);
}

button.edit-mode-btn {
  background-color: @bg_alt;
  color: @muted;
  border: 1px solid alpha(@border, 0.35);
  border-radius: 7px;
  padding: 4px 12px;
  font-size: 14px;
  font-weight: 600;
  -gtk-icon-size: 16px;
  box-shadow: none;
  min-height: 30px;
}

button.edit-mode-btn:hover {
  color: @fg;
  border-color: @aqua;
}

button.edit-mode-btn.active {
  background-color: alpha(@yellow, 0.18);
  color: @yellow;
  border-color: alpha(@yellow, 0.55);
}

button.pool-add-btn {
  background-color: alpha(@aqua, 0.16);
  color: @aqua;
  border: 1px solid alpha(@aqua, 0.4);
  border-radius: 6px;
  padding: 3px 10px;
  font-size: 13.5px;
  font-weight: 700;
  box-shadow: none;
  min-height: 28px;
}

button.pool-add-btn:hover {
  background-color: @aqua;
  color: @bg;
}

button.date-nav-btn {
  background-color: @bg2;
  color: @fg;
  border: 1px solid alpha(@border, 0.35);
  border-radius: 6px;
  padding: 2px 6px;
  -gtk-icon-size: 16px;
  box-shadow: none;
  min-width: 28px;
  min-height: 28px;
}

button.date-nav-btn:hover {
  border-color: @aqua;
  color: @aqua;
}

button.date-nav-btn:disabled {
  opacity: 0.38;
}

button.date-pill-btn {
  background-color: @bg2;
  color: @fg;
  border: 1px solid alpha(@border, 0.35);
  border-radius: 6px;
  padding: 2px 10px;
  font-size: 13px;
  font-weight: 600;
  box-shadow: none;
  min-height: 28px;
}

button.date-pill-btn:hover {
  border-color: @green;
  color: @green;
}

.legend-row {
  padding: 3px 2px;
}

.legend-name {
  color: @fg;
  font-size: 14px;
  font-weight: 600;
}

.legend-dur {
  color: @muted;
  font-size: 14px;
}

.record-card {
  background-color: @bg2;
  border: 1px solid alpha(@border, 0.22);
  border-radius: 8px;
  padding: 9px 12px;
}

.record-time {
  color: @blue;
  font-size: 13px;
  font-weight: 700;
}

.record-text {
  color: @fg;
  font-size: 15px;
}

.subtle-sep {
  background-color: alpha(@border, 0.2);
  min-height: 1px;
}

.status-ok {
  color: @green;
  font-size: 12px;
}

scrollbar slider {
  background-color: alpha(@border, 0.45);
  border-radius: 99px;
  min-width: 6px;
  min-height: 6px;
}

scrollbar slider:hover {
  background-color: @muted;
}

tooltip {
  background-color: @bg_alt;
  border: 1px solid @border;
  border-radius: 6px;
  color: @fg;
}

tooltip label {
  color: @fg;
  font-size: 12px;
}
"#;

/// Everforest 区分色板（按今日耗时排名依次分配，保证图例与时间轴一一对应）。
const PALETTE: &[(f64, f64, f64)] = &[
    (0.655, 0.753, 0.502), // green  #a7c080
    (0.498, 0.733, 0.702), // blue   #7fbbb3
    (0.859, 0.737, 0.498), // yellow #dbbc7f
    (0.902, 0.596, 0.459), // orange #e69875
    (0.514, 0.753, 0.573), // aqua   #83c092
    (0.839, 0.600, 0.714), // purple #d699b6
    (0.902, 0.494, 0.502), // red    #e67e80
    (0.522, 0.573, 0.537), // muted  #859289
];

fn rgb_for_index(idx: usize) -> (f64, f64, f64) {
    PALETTE[idx % PALETTE.len()]
}

fn hex_for_rgb(rgb: (f64, f64, f64)) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgb.0 * 255.0).round() as u8,
        (rgb.1 * 255.0).round() as u8,
        (rgb.2 * 255.0).round() as u8
    )
}

struct SharedUi {
    paths: AppPaths,
    config: Config,
    ui_state: UiState,
    active_tab: Tab,
    edit_mode: bool,
    selected_st_date: NaiveDate,
    today_total_seconds: i64,
    summary: DaySummary,
    bucket_colors: HashMap<String, (f64, f64, f64)>,
    prune_notice: Option<String>,
    record_notice: Option<String>,
    st_db: Option<ScreentimeDb>,
    plan_flushes: Vec<Rc<dyn Fn()>>,
    check_flushes: Vec<Rc<dyn Fn()>>,
    record_flushes: Vec<Rc<dyn Fn()>>,
}

struct UiWidgets {
    window: ApplicationWindow,
    root_panel: GtkBox,
    stack: Stack,
    tab_plan_btn: Button,
    tab_check_btn: Button,
    tab_record_btn: Button,
    header_meta: Label,
    edit_mode_btn: Button,

    // Plan tab
    plan_focus_list: GtkBox,
    plan_pool_list: GtkBox,
    plan_section_dropdown: DropDown,
    plan_section_names: Rc<RefCell<Vec<String>>>,

    // Check tab
    st_chevron: Image,
    st_badge: Label,
    st_body: GtkBox,
    st_total_label: Label,
    st_total_hint: Label,
    st_prev_btn: Button,
    st_date_btn: Button,
    st_next_btn: Button,
    st_timeline: DrawingArea,
    st_legend_list: GtkBox,

    tasks_chevron: Image,
    tasks_badge: Label,
    tasks_body: GtkBox,
    tasks_list: GtkBox,

    routines_chevron: Image,
    routines_badge: Label,
    routines_body: GtkBox,
    routines_list: GtkBox,

    policies_chevron: Image,
    policies_badge: Label,
    policies_body: GtkBox,
    policies_freeze_label: Label,
    policies_prune_label: Label,
    policies_list: GtkBox,

    // Record tab
    record_notice_label: Label,
    record_list: GtkBox,
}

pub fn validate_css() -> Result<Vec<String>> {
    // 若无 display 也可创建 CssProvider 做语法校验，先尝试初始化 GTK 类型系统
    let _ = gtk4::init();
    let errors = Rc::new(RefCell::new(Vec::new()));
    let provider = CssProvider::new();
    let errs_c = errors.clone();
    provider.connect_parsing_error(move |_, section, err| {
        let loc = section.start_location();
        errs_c
            .borrow_mut()
            .push(format!("line {}:{}: {}", loc.lines() + 1, loc.line_chars() + 1, err.message()));
    });
    provider.load_from_string(EVERFOREST_CSS);
    let out = errors.borrow().clone();
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMode {
    Focus,
    ToggleAny,
    ToggleSameTab,
}

pub fn run_ui(
    paths: AppPaths,
    config: Config,
    initial_tab: Tab,
    mode: OpenMode,
    initial_fullscreen: bool,
) -> Result<()> {
    paths.ensure_dirs()?;

    // 单实例：若已有窗口在监听，按模式切换 Tab / 聚焦 / 收回关闭后退出
    let cmd = match mode {
        OpenMode::Focus => UiCommand::Open {
            tab: initial_tab,
            fullscreen: initial_fullscreen,
        },
        OpenMode::ToggleAny => UiCommand::Toggle {
            tab: initial_tab,
            close_any_tab: true,
            fullscreen: initial_fullscreen,
        },
        OpenMode::ToggleSameTab => UiCommand::Toggle {
            tab: initial_tab,
            close_any_tab: false,
            fullscreen: initial_fullscreen,
        },
    };
    if try_send_ui_command(&paths.ui_sock, &cmd) {
        return Ok(());
    }

    // Wayland 下 GTK4 默认使用 prgname 作为 xdg_toplevel app_id，设为 "reminder"
    glib::set_prgname(Some("reminder"));
    glib::set_application_name("Reminder");

    let (cmd_tx, cmd_rx) = mpsc::channel::<UiCommand>();
    let ui_sock = paths.ui_sock.clone();
    if ui_sock.exists() {
        let _ = fs::remove_file(&ui_sock);
    }
    let listener = UnixListener::bind(&ui_sock).ok();
    let cleanup_sock = paths.ui_sock.clone();

    if let Some(listener) = listener {
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut line = String::new();
                if BufReader::new(stream).read_line(&mut line).is_ok() {
                    if let Ok(cmd) = serde_json::from_str::<UiCommand>(line.trim()) {
                        if cmd_tx.send(cmd).is_err() {
                            break;
                        }
                    }
                }
            }
        });
    }

    let app = Application::builder()
        .flags(ApplicationFlags::NON_UNIQUE)
        .build();

    let cmd_rx = Rc::new(RefCell::new(Some(cmd_rx)));
    let st_db = ScreentimeDb::open_readonly(&paths.screentime_db)
        .ok()
        .flatten();
    let init_date = logical_today(config.day_start_hour());
    let state = Rc::new(RefCell::new(SharedUi {
        ui_state: paths.load_ui_state(),
        paths,
        config,
        active_tab: initial_tab,
        edit_mode: false,
        selected_st_date: init_date,
        today_total_seconds: 0,
        summary: DaySummary::default(),
        bucket_colors: HashMap::new(),
        prune_notice: None,
        record_notice: None,
        st_db,
        plan_flushes: Vec::new(),
        check_flushes: Vec::new(),
        record_flushes: Vec::new(),
    }));

    app.connect_activate(move |app| {
        load_css();
        let widgets = build_window(app, state.clone());
        let init_tab = state.borrow().active_tab;
        apply_tab(&state, &widgets, init_tab);
        apply_presentation_mode(&widgets, initial_fullscreen);
        refresh_all(&state, &widgets);
        widgets.window.present();

        // 监听单实例 IPC 命令
        if let Some(rx) = cmd_rx.borrow_mut().take() {
            let st_c = state.clone();
            let w_c = widgets.clone();
            glib::timeout_add_local(Duration::from_millis(120), move || {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        UiCommand::Open { tab, fullscreen } => {
                            flush_inline_edits(&st_c);
                            apply_tab(&st_c, &w_c, tab);
                            apply_presentation_mode(&w_c, fullscreen);
                            refresh_all(&st_c, &w_c);
                            w_c.window.present();
                        }
                        UiCommand::Toggle {
                            tab,
                            close_any_tab,
                            fullscreen,
                        } => {
                            flush_inline_edits(&st_c);
                            let cur_tab = st_c.borrow().active_tab;
                            if close_any_tab || cur_tab == tab {
                                w_c.window.close();
                                return glib::ControlFlow::Break;
                            }
                            apply_tab(&st_c, &w_c, tab);
                            apply_presentation_mode(&w_c, fullscreen);
                            refresh_all(&st_c, &w_c);
                            w_c.window.present();
                        }
                        UiCommand::Close => {
                            flush_inline_edits(&st_c);
                            w_c.window.close();
                            return glib::ControlFlow::Break;
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
        }

        // 每 5 秒刷新一次屏幕使用时间与当前时刻标记线
        let st_t = state.clone();
        let w_t = widgets.clone();
        glib::timeout_add_local(Duration::from_secs(5), move || {
            refresh_screentime(&st_t, &w_t);
            update_header_meta(&st_t, &w_t);
            glib::ControlFlow::Continue
        });
    });

    let exit_code = app.run_with_args::<&str>(&[]);
    let _ = fs::remove_file(&cleanup_sock);
    if exit_code != glib::ExitCode::SUCCESS {
        anyhow::bail!("GTK 应用异常退出: {:?}", exit_code);
    }
    Ok(())
}

impl Clone for UiWidgets {
    fn clone(&self) -> Self {
        Self {
            window: self.window.clone(),
            root_panel: self.root_panel.clone(),
            stack: self.stack.clone(),
            tab_plan_btn: self.tab_plan_btn.clone(),
            tab_check_btn: self.tab_check_btn.clone(),
            tab_record_btn: self.tab_record_btn.clone(),
            header_meta: self.header_meta.clone(),
            edit_mode_btn: self.edit_mode_btn.clone(),
            plan_focus_list: self.plan_focus_list.clone(),
            plan_pool_list: self.plan_pool_list.clone(),
            plan_section_dropdown: self.plan_section_dropdown.clone(),
            plan_section_names: self.plan_section_names.clone(),
            st_chevron: self.st_chevron.clone(),
            st_badge: self.st_badge.clone(),
            st_body: self.st_body.clone(),
            st_total_label: self.st_total_label.clone(),
            st_total_hint: self.st_total_hint.clone(),
            st_prev_btn: self.st_prev_btn.clone(),
            st_date_btn: self.st_date_btn.clone(),
            st_next_btn: self.st_next_btn.clone(),
            st_timeline: self.st_timeline.clone(),
            st_legend_list: self.st_legend_list.clone(),
            tasks_chevron: self.tasks_chevron.clone(),
            tasks_badge: self.tasks_badge.clone(),
            tasks_body: self.tasks_body.clone(),
            tasks_list: self.tasks_list.clone(),
            routines_chevron: self.routines_chevron.clone(),
            routines_badge: self.routines_badge.clone(),
            routines_body: self.routines_body.clone(),
            routines_list: self.routines_list.clone(),
            policies_chevron: self.policies_chevron.clone(),
            policies_badge: self.policies_badge.clone(),
            policies_body: self.policies_body.clone(),
            policies_freeze_label: self.policies_freeze_label.clone(),
            policies_prune_label: self.policies_prune_label.clone(),
            policies_list: self.policies_list.clone(),
            record_notice_label: self.record_notice_label.clone(),
            record_list: self.record_list.clone(),
        }
    }
}

fn load_css() {
    let provider = CssProvider::new();
    provider.connect_parsing_error(|_, section, err| {
        let loc = section.start_location();
        tracing::warn!(
            line = loc.lines() + 1,
            col = loc.line_chars() + 1,
            error = %err.message(),
            "GTK CSS 解析警告"
        );
    });
    provider.load_from_string(EVERFOREST_CSS);
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn build_window(app: &Application, state: Rc<RefCell<SharedUi>>) -> UiWidgets {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Reminder")
        .default_width(680)
        .default_height(760)
        .build();
    window.add_css_class("reminder-window");

    let backdrop = GtkBox::new(Orientation::Vertical, 0);
    backdrop.add_css_class("backdrop-box");
    backdrop.set_hexpand(true);
    backdrop.set_vexpand(true);

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.add_css_class("root-box");
    backdrop.append(&root);
    window.set_child(Some(&backdrop));

    // Top tab bar
    let tab_bar = GtkBox::new(Orientation::Horizontal, 6);
    tab_bar.add_css_class("tab-bar");

    let tab_plan_btn = Button::with_label("计划 Plan");
    tab_plan_btn.add_css_class("tab-btn");
    let tab_check_btn = Button::with_label("检视 Check");
    tab_check_btn.add_css_class("tab-btn");
    let tab_record_btn = Button::with_label("记录 Record");
    tab_record_btn.add_css_class("tab-btn");

    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);

    let header_meta = Label::new(None);
    header_meta.add_css_class("header-meta");

    let edit_mode_btn = Button::new();
    set_button_icon_label(&edit_mode_btn, "document-edit-symbolic", 16, "编辑");
    edit_mode_btn.add_css_class("edit-mode-btn");
    edit_mode_btn.set_tooltip_text(Some("切换全局编辑模式（Plan / Check / Record 均适用）"));

    tab_bar.append(&tab_plan_btn);
    tab_bar.append(&tab_check_btn);
    tab_bar.append(&tab_record_btn);
    tab_bar.append(&spacer);
    tab_bar.append(&header_meta);
    tab_bar.append(&edit_mode_btn);
    root.append(&tab_bar);

    let stack = Stack::new();
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    stack.set_transition_duration(120);
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    root.append(&stack);

    // Build Plan tab
    let (plan_page, plan_focus_list, plan_pool_list, plan_section_dropdown, plan_section_names, plan_focus_entry, plan_focus_add_btn, plan_pool_entry, plan_pool_add_btn, plan_done_btn) =
        build_plan_page();
    stack.add_named(&plan_page, Some("plan"));

    // Build Check tab
    let (
        check_page,
        st_header_btn,
        st_chevron,
        st_badge,
        st_body,
        st_total_label,
        st_total_hint,
        st_prev_btn,
        st_date_btn,
        st_next_btn,
        st_timeline,
        st_legend_list,
        tasks_header_btn,
        tasks_chevron,
        tasks_badge,
        tasks_body,
        tasks_list,
        routines_header_btn,
        routines_chevron,
        routines_badge,
        routines_body,
        routines_list,
        policies_header_btn,
        policies_chevron,
        policies_badge,
        policies_body,
        policies_freeze_label,
        policies_prune_label,
        policies_list,
    ) = build_check_page(state.clone());
    stack.add_named(&check_page, Some("check"));

    // Build Record tab
    let (record_page, record_text_view, record_submit_btn, record_notice_label, record_list) =
        build_record_page();
    stack.add_named(&record_page, Some("record"));

    let widgets = UiWidgets {
        window: window.clone(),
        root_panel: root,
        stack,
        tab_plan_btn: tab_plan_btn.clone(),
        tab_check_btn: tab_check_btn.clone(),
        tab_record_btn: tab_record_btn.clone(),
        header_meta,
        edit_mode_btn: edit_mode_btn.clone(),
        plan_focus_list,
        plan_pool_list,
        plan_section_dropdown,
        plan_section_names,
        st_chevron,
        st_badge,
        st_body,
        st_total_label,
        st_total_hint,
        st_prev_btn: st_prev_btn.clone(),
        st_date_btn: st_date_btn.clone(),
        st_next_btn: st_next_btn.clone(),
        st_timeline,
        st_legend_list,
        tasks_chevron,
        tasks_badge,
        tasks_body,
        tasks_list,
        routines_chevron,
        routines_badge,
        routines_body,
        routines_list,
        policies_chevron,
        policies_badge,
        policies_body,
        policies_freeze_label,
        policies_prune_label,
        policies_list,
        record_notice_label,
        record_list,
    };

    // Tab clicks
    {
        let st = state.clone();
        let w = widgets.clone();
        tab_plan_btn.connect_clicked(move |_| {
            flush_inline_edits(&st);
            apply_tab(&st, &w, Tab::Plan);
            refresh_all(&st, &w);
        });
    }
    {
        let st = state.clone();
        let w = widgets.clone();
        tab_check_btn.connect_clicked(move |_| {
            flush_inline_edits(&st);
            apply_tab(&st, &w, Tab::Check);
            refresh_all(&st, &w);
        });
    }
    {
        let st = state.clone();
        let w = widgets.clone();
        tab_record_btn.connect_clicked(move |_| {
            flush_inline_edits(&st);
            apply_tab(&st, &w, Tab::Record);
            refresh_all(&st, &w);
        });
    }

    // Global keyboard controller (Capture phase so Esc always closes even inside Entry/TextView)
    let key_ctrl = EventControllerKey::new();
    key_ctrl.set_propagation_phase(PropagationPhase::Capture);
    {
        let st = state.clone();
        let w = widgets.clone();
        key_ctrl.connect_key_pressed(move |_, keyval, _keycode, modifiers| {
            if keyval == gdk::Key::Escape {
                flush_inline_edits(&st);
                w.window.close();
                return glib::Propagation::Stop;
            }
            if modifiers.contains(gdk::ModifierType::ALT_MASK) {
                match keyval {
                    gdk::Key::_1 => {
                        flush_inline_edits(&st);
                        apply_tab(&st, &w, Tab::Plan);
                        refresh_all(&st, &w);
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_2 => {
                        flush_inline_edits(&st);
                        apply_tab(&st, &w, Tab::Check);
                        refresh_all(&st, &w);
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_3 => {
                        flush_inline_edits(&st);
                        apply_tab(&st, &w, Tab::Record);
                        refresh_all(&st, &w);
                        return glib::Propagation::Stop;
                    }
                    _ => {}
                }
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(key_ctrl);

    // Plan tab actions
    {
        let st = state.clone();
        let w = widgets.clone();
        let entry_c = plan_focus_entry.clone();
        let add_focus = Rc::new(move || {
            let text = entry_c.text().trim().to_string();
            if text.is_empty() {
                return;
            }
            if with_today_daily(&st.borrow(), |daily| {
                daily.add_focus(&text);
                daily.save()
            })
            .is_ok()
            {
                entry_c.set_text("");
                refresh_all(&st, &w);
            }
        });
        let add_f1 = add_focus.clone();
        plan_focus_add_btn.connect_clicked(move |_| add_f1());
        plan_focus_entry.connect_activate(move |_| add_focus());
    }

    {
        let st = state.clone();
        let w = widgets.clone();
        let entry_c = plan_pool_entry.clone();
        let add_pool = Rc::new(move || {
            let text = entry_c.text().trim().to_string();
            if text.is_empty() {
                return;
            }
            let trails_dir = st.borrow().config.resolved_trails_dir();
            let selected = w.plan_section_dropdown.selected() as usize;
            let section = w
                .plan_section_names
                .borrow()
                .get(selected)
                .cloned();
            if let Ok(mut events) = EventsFile::load(&trails_dir) {
                events.add_item(section.as_deref(), &text);
                if events.save().is_ok() {
                    entry_c.set_text("");
                    refresh_plan(&st, &w);
                }
            }
        });
        let add_p1 = add_pool.clone();
        plan_pool_add_btn.connect_clicked(move |_| add_p1());
        plan_pool_entry.connect_activate(move |_| add_pool());
    }

    {
        let st = state.clone();
        let w = widgets.clone();
        plan_done_btn.connect_clicked(move |_| {
            {
                let mut s = st.borrow_mut();
                let trails_dir = s.config.resolved_trails_dir();
                let today_date = logical_today(s.config.day_start_hour());
                let today = today_date.format("%Y-%m-%d").to_string();
                let routines = RoutinesFile::load(&trails_dir)
                    .map(|r| r.items)
                    .unwrap_or_default();
                let _ = DailyFile::load_or_create(&trails_dir, today_date, &routines);
                s.ui_state.planned_date = Some(today);
                let _ = s.paths.save_ui_state(&s.ui_state);
            }
            apply_tab(&st, &w, Tab::Check);
            refresh_all(&st, &w);
        });
    }

    // Global edit mode toggle (top-right, applies to Plan / Check / Record)
    {
        let st = state.clone();
        let w = widgets.clone();
        edit_mode_btn.connect_clicked(move |_| {
            flush_inline_edits(&st);
            {
                let mut s = st.borrow_mut();
                s.edit_mode = !s.edit_mode;
            }
            refresh_all(&st, &w);
        });
    }

    // Check section fold toggles
    bind_fold_toggle(st_header_btn, state.clone(), widgets.clone(), |sec| {
        sec.screentime = !sec.screentime;
    });
    bind_fold_toggle(tasks_header_btn, state.clone(), widgets.clone(), |sec| {
        sec.today_tasks = !sec.today_tasks;
    });
    bind_fold_toggle(routines_header_btn, state.clone(), widgets.clone(), |sec| {
        sec.routines = !sec.routines;
    });
    bind_fold_toggle(policies_header_btn, state.clone(), widgets.clone(), |sec| {
        sec.policies = !sec.policies;
    });

    // Screen Time 历史日期切换
    {
        let st = state.clone();
        let w = widgets.clone();
        st_prev_btn.connect_clicked(move |_| {
            {
                let mut s = st.borrow_mut();
                if let Some(prev) = s.selected_st_date.pred_opt() {
                    s.selected_st_date = prev;
                }
            }
            refresh_screentime(&st, &w);
        });
    }
    {
        let st = state.clone();
        let w = widgets.clone();
        st_next_btn.connect_clicked(move |_| {
            {
                let mut s = st.borrow_mut();
                let today = logical_today(s.config.day_start_hour());
                if s.selected_st_date < today {
                    if let Some(next) = s.selected_st_date.succ_opt() {
                        s.selected_st_date = next.min(today);
                    }
                }
            }
            refresh_screentime(&st, &w);
        });
    }
    {
        let st = state.clone();
        let w = widgets.clone();
        st_date_btn.connect_clicked(move |_| {
            {
                let mut s = st.borrow_mut();
                s.selected_st_date = logical_today(s.config.day_start_hour());
            }
            refresh_screentime(&st, &w);
        });
    }

    // Record submit action (button + Ctrl+Enter)
    let submit_record = {
        let st = state.clone();
        let w = widgets.clone();
        let tv = record_text_view.clone();
        Rc::new(move || {
            let buf = tv.buffer();
            let text = buf
                .text(&buf.start_iter(), &buf.end_iter(), false)
                .trim()
                .to_string();
            if text.is_empty() {
                return;
            }
            let hhmm = Local::now().format("%H:%M").to_string();
            let res = with_today_daily(&st.borrow(), |daily| {
                daily.append_record(&hhmm, &text);
                daily.save()
            });
            if res.is_ok() {
                buf.set_text("");
                st.borrow_mut().record_notice = Some(format!("已写入 {hhmm}"));
                refresh_record(&st, &w);
            }
        })
    };
    {
        let sr = submit_record.clone();
        record_submit_btn.connect_clicked(move |_| sr());
    }
    let rec_key = EventControllerKey::new();
    rec_key.set_propagation_phase(PropagationPhase::Capture);
    rec_key.connect_key_pressed(move |_, keyval, _, modifiers| {
        let is_enter = keyval == gdk::Key::Return || keyval == gdk::Key::KP_Enter;
        if is_enter && modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
            submit_record();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    record_text_view.add_controller(rec_key);

    widgets
}

fn bind_fold_toggle<F>(btn: Button, state: Rc<RefCell<SharedUi>>, widgets: UiWidgets, toggle: F)
where
    F: Fn(&mut crate::config::CheckSections) + 'static,
{
    btn.connect_clicked(move |_| {
        {
            let mut s = state.borrow_mut();
            toggle(&mut s.ui_state.sections);
            let _ = s.paths.save_ui_state(&s.ui_state);
        }
        apply_fold_states(&state, &widgets);
    });
}

#[allow(clippy::type_complexity)]
fn build_plan_page() -> (
    ScrolledWindow,
    GtkBox,
    GtkBox,
    DropDown,
    Rc<RefCell<Vec<String>>>,
    Entry,
    Button,
    Entry,
    Button,
    Button,
) {
    let scroll = make_fast_scrolled_window();

    let outer = GtkBox::new(Orientation::Vertical, 12);
    outer.set_margin_bottom(6);
    scroll.set_child(Some(&outer));

    // Upper card: 今日聚焦
    let focus_card = GtkBox::new(Orientation::Vertical, 8);
    focus_card.add_css_class("card");

    let focus_title = Label::new(Some("今日聚焦"));
    focus_title.add_css_class("section-title");
    focus_title.set_halign(Align::Start);
    focus_card.append(&focus_title);

    let focus_list = GtkBox::new(Orientation::Vertical, 4);
    focus_card.append(&focus_list);

    let focus_add_row = GtkBox::new(Orientation::Horizontal, 8);
    let focus_entry = Entry::new();
    focus_entry.set_placeholder_text(Some("新增一条今日聚焦事项…"));
    focus_entry.set_hexpand(true);
    let focus_add_btn = Button::with_label("添加");
    focus_add_btn.add_css_class("action-btn");
    focus_add_row.append(&focus_entry);
    focus_add_row.append(&focus_add_btn);
    focus_card.append(&focus_add_row);
    outer.append(&focus_card);

    // Lower card: 过往与事件池
    let pool_card = GtkBox::new(Orientation::Vertical, 8);
    pool_card.add_css_class("card");

    let pool_title = Label::new(Some("过往与事件池"));
    pool_title.add_css_class("section-title");
    pool_title.set_halign(Align::Start);
    pool_card.append(&pool_title);

    let pool_list = GtkBox::new(Orientation::Vertical, 4);
    pool_card.append(&pool_list);

    let sep = Separator::new(Orientation::Horizontal);
    sep.add_css_class("subtle-sep");
    pool_card.append(&sep);

    let section_names = Rc::new(RefCell::new(vec!["进行中".to_string()]));
    let section_model = StringList::new(&["进行中"]);
    let section_dropdown = DropDown::new(Some(section_model), gtk4::Expression::NONE);

    let pool_add_row = GtkBox::new(Orientation::Horizontal, 8);
    let pool_entry = Entry::new();
    pool_entry.set_placeholder_text(Some("记录到 events.md 事件池…"));
    pool_entry.set_hexpand(true);
    let pool_add_btn = Button::with_label("入池");
    pool_add_btn.add_css_class("action-btn");
    pool_add_row.append(&section_dropdown);
    pool_add_row.append(&pool_entry);
    pool_add_row.append(&pool_add_btn);
    pool_card.append(&pool_add_row);
    outer.append(&pool_card);

    // Footer action
    let footer = GtkBox::new(Orientation::Horizontal, 8);
    let hint = Label::new(Some("Alt+1/2/3 切换 · Esc 关闭"));
    hint.add_css_class("muted-label");
    hint.set_hexpand(true);
    hint.set_halign(Align::Start);
    let done_btn = Button::with_label("完成规划");
    done_btn.add_css_class("primary-btn");
    footer.append(&hint);
    footer.append(&done_btn);
    outer.append(&footer);

    (
        scroll,
        focus_list,
        pool_list,
        section_dropdown,
        section_names,
        focus_entry,
        focus_add_btn,
        pool_entry,
        pool_add_btn,
        done_btn,
    )
}

#[allow(clippy::type_complexity)]
fn build_check_page(
    state: Rc<RefCell<SharedUi>>,
) -> (
    ScrolledWindow,
    Button,
    Image,
    Label,
    GtkBox,
    Label,
    Label,
    Button,
    Button,
    Button,
    DrawingArea,
    GtkBox,
    Button,
    Image,
    Label,
    GtkBox,
    GtkBox,
    Button,
    Image,
    Label,
    GtkBox,
    GtkBox,
    Button,
    Image,
    Label,
    GtkBox,
    Label,
    Label,
    GtkBox,
) {
    let scroll = make_fast_scrolled_window();

    let outer = GtkBox::new(Orientation::Vertical, 10);
    outer.set_margin_bottom(6);
    scroll.set_child(Some(&outer));

    // Card 1: 屏幕使用时间（收起时常驻 00:00 -> 24:00 当天长条，展开显示详细统计与图例）
    let (st_card, st_header_btn, st_chevron, st_badge, st_body) =
        make_collapsible_card("屏幕使用时间");

    let st_timeline = DrawingArea::new();
    st_timeline.set_hexpand(true);
    st_timeline.set_content_height(72);
    st_timeline.set_has_tooltip(true);
    {
        let st_draw = state.clone();
        st_timeline.set_draw_func(move |_, cr, width, height| {
            draw_timeline(cr, width as f64, height as f64, &st_draw.borrow());
        });
    }
    {
        let st_tip = state.clone();
        st_timeline.connect_query_tooltip(move |widget, x, y, _keyboard_mode, tooltip| {
            let width = widget.width() as f64;
            if width <= 1.0 {
                return false;
            }
            if !(4.0..=46.0).contains(&(y as f64)) {
                return false;
            }
            let s = st_tip.borrow();
            let text = timeline_tooltip_text(
                x as f64,
                width,
                &s.summary,
                s.config.day_start_hour(),
            );
            tooltip.set_text(Some(&text));
            true
        });
    }
    st_card.insert_child_after(&st_timeline, Some(&st_header_btn));

    let st_total_row = GtkBox::new(Orientation::Horizontal, 8);
    let st_total_label = Label::new(Some("0m"));
    st_total_label.add_css_class("hero-time");
    let start_h = state.borrow().config.day_start_hour();
    let range_text = if start_h == 0 {
        "今日活跃时长 · 00:00 → 24:00".to_string()
    } else {
        format!("今日活跃时长 · {start_h:02}:00 → 次日 {start_h:02}:00")
    };
    let st_total_hint = Label::new(Some(&range_text));
    st_total_hint.add_css_class("muted-label");
    st_total_hint.set_valign(Align::End);
    st_total_hint.set_margin_bottom(4);
    st_total_hint.set_hexpand(true);
    st_total_hint.set_halign(Align::Start);

    let nav_box = GtkBox::new(Orientation::Horizontal, 4);
    nav_box.set_valign(Align::Center);
    let st_prev_btn = make_icon_button(
        "pan-start-symbolic",
        16,
        "date-nav-btn",
        "查看前一天屏幕使用时间",
    );
    let st_date_btn = Button::with_label("今天");
    st_date_btn.add_css_class("date-pill-btn");
    st_date_btn.set_tooltip_text(Some("点击回到今天"));
    let st_next_btn = make_icon_button(
        "pan-end-symbolic",
        16,
        "date-nav-btn",
        "查看后一天屏幕使用时间",
    );
    nav_box.append(&st_prev_btn);
    nav_box.append(&st_date_btn);
    nav_box.append(&st_next_btn);

    st_total_row.append(&st_total_label);
    st_total_row.append(&st_total_hint);
    st_total_row.append(&nav_box);
    st_body.append(&st_total_row);

    let st_legend_list = GtkBox::new(Orientation::Vertical, 4);
    st_legend_list.set_margin_top(4);
    st_body.append(&st_legend_list);
    outer.append(&st_card);

    // Card 2: 今日聚焦任务
    let (tasks_card, tasks_header_btn, tasks_chevron, tasks_badge, tasks_body) =
        make_collapsible_card("今日聚焦任务");
    let tasks_list = GtkBox::new(Orientation::Vertical, 4);
    tasks_body.append(&tasks_list);
    outer.append(&tasks_card);

    // Card 3: 每日日常
    let (routines_card, routines_header_btn, routines_chevron, routines_badge, routines_body) =
        make_collapsible_card("每日日常");
    let routines_list = GtkBox::new(Orientation::Vertical, 4);
    routines_body.append(&routines_list);
    outer.append(&routines_card);

    // Card 4: RSIP 国策树
    let (policies_card, policies_header_btn, policies_chevron, policies_badge, policies_body) =
        make_collapsible_card("RSIP 国策树");
    let policies_freeze_label = Label::new(Some("当前冻结：无"));
    policies_freeze_label.add_css_class("freeze-banner");
    policies_freeze_label.set_halign(Align::Fill);
    policies_freeze_label.set_xalign(0.0);
    policies_freeze_label.set_wrap(true);
    policies_body.append(&policies_freeze_label);

    let policies_prune_label = Label::new(None);
    policies_prune_label.add_css_class("prune-hint");
    policies_prune_label.set_halign(Align::Start);
    policies_prune_label.set_visible(false);
    policies_body.append(&policies_prune_label);

    let policies_list = GtkBox::new(Orientation::Vertical, 2);
    policies_body.append(&policies_list);
    outer.append(&policies_card);

    (
        scroll,
        st_header_btn,
        st_chevron,
        st_badge,
        st_body,
        st_total_label,
        st_total_hint,
        st_prev_btn,
        st_date_btn,
        st_next_btn,
        st_timeline,
        st_legend_list,
        tasks_header_btn,
        tasks_chevron,
        tasks_badge,
        tasks_body,
        tasks_list,
        routines_header_btn,
        routines_chevron,
        routines_badge,
        routines_body,
        routines_list,
        policies_header_btn,
        policies_chevron,
        policies_badge,
        policies_body,
        policies_freeze_label,
        policies_prune_label,
        policies_list,
    )
}

fn make_collapsible_card(title: &str) -> (GtkBox, Button, Image, Label, GtkBox) {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("card");

    let header_btn = Button::new();
    header_btn.add_css_class("section-header-btn");

    let header_row = GtkBox::new(Orientation::Horizontal, 8);
    let chevron = Image::from_icon_name("pan-down-symbolic");
    chevron.set_pixel_size(22);
    chevron.add_css_class("section-chevron");
    let title_lbl = Label::new(Some(title));
    title_lbl.add_css_class("section-title");
    title_lbl.set_hexpand(true);
    title_lbl.set_halign(Align::Start);
    let badge = Label::new(None);
    badge.add_css_class("section-badge");

    header_row.append(&chevron);
    header_row.append(&title_lbl);
    header_row.append(&badge);
    header_btn.set_child(Some(&header_row));

    let body = GtkBox::new(Orientation::Vertical, 6);
    card.append(&header_btn);
    card.append(&body);
    (card, header_btn, chevron, badge, body)
}

fn make_icon_button(icon_name: &str, pixel_size: i32, css_class: &str, tooltip: &str) -> Button {
    let btn = Button::new();
    let img = Image::from_icon_name(icon_name);
    img.set_pixel_size(pixel_size);
    btn.set_child(Some(&img));
    btn.add_css_class(css_class);
    btn.set_tooltip_text(Some(tooltip));
    btn
}

fn set_button_icon_label(btn: &Button, icon_name: &str, pixel_size: i32, text: &str) {
    let row = GtkBox::new(Orientation::Horizontal, 6);
    let img = Image::from_icon_name(icon_name);
    img.set_pixel_size(pixel_size);
    let lbl = Label::new(Some(text));
    row.append(&img);
    row.append(&lbl);
    btn.set_child(Some(&row));
}

fn make_fast_scrolled_window() -> ScrolledWindow {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    // 补偿 Niri 触控板 scroll-factor 0.2（5x），同时提高鼠标滚轮单格步进速度
    let ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
    ctrl.set_propagation_phase(PropagationPhase::Capture);
    let scroll_c = scroll.clone();
    ctrl.connect_scroll(move |c, _dx, dy| {
        let delta_px = match c.unit() {
            gdk::ScrollUnit::Surface => dy * 5.0,
            _ => dy * 108.0,
        };
        let vadj = scroll_c.vadjustment();
        let max_val = (vadj.upper() - vadj.page_size()).max(vadj.lower());
        let next = (vadj.value() + delta_px).clamp(vadj.lower(), max_val);
        vadj.set_value(next);
        glib::Propagation::Stop
    });
    scroll.add_controller(ctrl);
    scroll
}

fn build_record_page() -> (ScrolledWindow, TextView, Button, Label, GtkBox) {
    let scroll = make_fast_scrolled_window();

    let outer = GtkBox::new(Orientation::Vertical, 12);
    outer.set_margin_bottom(6);
    scroll.set_child(Some(&outer));

    let input_card = GtkBox::new(Orientation::Vertical, 8);
    input_card.add_css_class("card");

    let title = Label::new(Some("随手记录"));
    title.add_css_class("section-title");
    title.set_halign(Align::Start);
    input_card.append(&title);

    let text_view = TextView::new();
    text_view.set_wrap_mode(WrapMode::WordChar);
    text_view.set_height_request(116);
    text_view.set_hexpand(true);
    input_card.append(&text_view);

    let action_row = GtkBox::new(Orientation::Horizontal, 8);
    let hint = Label::new(Some("Ctrl+Enter 快速提交 · 自动写入 ## 记录与总结"));
    hint.add_css_class("muted-label");
    hint.set_hexpand(true);
    hint.set_halign(Align::Start);

    let notice_label = Label::new(None);
    notice_label.add_css_class("status-ok");

    let submit_btn = Button::with_label("记录");
    submit_btn.add_css_class("primary-btn");

    action_row.append(&hint);
    action_row.append(&notice_label);
    action_row.append(&submit_btn);
    input_card.append(&action_row);
    outer.append(&input_card);

    let list_card = GtkBox::new(Orientation::Vertical, 8);
    list_card.add_css_class("card");
    let list_title = Label::new(Some("今日记录"));
    list_title.add_css_class("section-title");
    list_title.set_halign(Align::Start);
    list_card.append(&list_title);

    let record_list = GtkBox::new(Orientation::Vertical, 6);
    list_card.append(&record_list);
    outer.append(&list_card);

    (scroll, text_view, submit_btn, notice_label, record_list)
}

fn apply_presentation_mode(widgets: &UiWidgets, fullscreen: bool) {
    if fullscreen {
        widgets.window.add_css_class("fullscreen-backdrop");
        widgets.root_panel.add_css_class("fullscreen-panel");
        widgets.root_panel.set_halign(Align::Center);
        widgets.root_panel.set_valign(Align::Center);
        widgets.root_panel.set_hexpand(true);
        widgets.root_panel.set_vexpand(true);
        widgets.root_panel.set_size_request(680, 760);
        widgets.window.fullscreen();
    } else {
        widgets.window.unfullscreen();
        widgets.window.remove_css_class("fullscreen-backdrop");
        widgets.root_panel.remove_css_class("fullscreen-panel");
        widgets.root_panel.set_halign(Align::Fill);
        widgets.root_panel.set_valign(Align::Fill);
        widgets.root_panel.set_hexpand(true);
        widgets.root_panel.set_vexpand(true);
        widgets.root_panel.set_size_request(-1, -1);
    }
}

fn apply_tab(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets, tab: Tab) {
    state.borrow_mut().active_tab = tab;
    widgets.stack.set_visible_child_name(tab.as_str());

    for (btn, active) in [
        (&widgets.tab_plan_btn, tab == Tab::Plan),
        (&widgets.tab_check_btn, tab == Tab::Check),
        (&widgets.tab_record_btn, tab == Tab::Record),
    ] {
        if active {
            btn.add_css_class("active");
        } else {
            btn.remove_css_class("active");
        }
    }
}

fn apply_fold_states(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let sec = state.borrow().ui_state.sections.clone();
    for (open, chev, body) in [
        (sec.screentime, &widgets.st_chevron, &widgets.st_body),
        (sec.today_tasks, &widgets.tasks_chevron, &widgets.tasks_body),
        (sec.routines, &widgets.routines_chevron, &widgets.routines_body),
        (sec.policies, &widgets.policies_chevron, &widgets.policies_body),
    ] {
        chev.set_icon_name(Some(if open {
            "pan-down-symbolic"
        } else {
            "pan-end-symbolic"
        }));
        body.set_visible(open);
    }
}

fn refresh_all(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    update_edit_mode_button(state, widgets);
    apply_fold_states(state, widgets);
    refresh_screentime(state, widgets);
    refresh_plan(state, widgets);
    refresh_check_lists(state, widgets);
    refresh_record(state, widgets);
    update_header_meta(state, widgets);
}

fn update_edit_mode_button(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let edit_mode = state.borrow().edit_mode;
    if edit_mode {
        set_button_icon_label(&widgets.edit_mode_btn, "object-select-symbolic", 16, "完成");
        widgets.edit_mode_btn.add_css_class("active");
    } else {
        set_button_icon_label(&widgets.edit_mode_btn, "document-edit-symbolic", 16, "编辑");
        widgets.edit_mode_btn.remove_css_class("active");
    }
}

fn update_header_meta(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let s = state.borrow();
    let date_str = logical_today(s.config.day_start_hour())
        .format("%m-%d")
        .to_string();
    let dur = format_duration_compact(s.today_total_seconds);
    widgets.header_meta.set_text(&format!("{date_str} · {dur}"));
}

fn refresh_screentime(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let day_start_hour = state.borrow().config.day_start_hour();
    let today = logical_today(day_start_hour);
    let selected_date = {
        let mut s = state.borrow_mut();
        if s.selected_st_date > today {
            s.selected_st_date = today;
        }
        s.selected_st_date
    };
    let is_today = selected_date == today;

    let live = if is_today {
        let sock = state.borrow().paths.daemon_sock.clone();
        send_daemon_request_sync_timeout(&sock, &DaemonRequest::Status, Duration::from_millis(250))
            .ok()
            .and_then(|r| r.live_session)
    } else {
        None
    };

    let summary = {
        let mut s = state.borrow_mut();
        if s.st_db.is_none() {
            s.st_db = ScreentimeDb::open_readonly(&s.paths.screentime_db)
                .ok()
                .flatten();
        }
        load_day_summary(
            s.st_db.as_ref(),
            &s.paths,
            selected_date,
            day_start_hour,
            live.as_ref(),
        )
    };

    let mut colors = HashMap::new();
    for (idx, b) in summary.buckets.iter().enumerate() {
        colors.insert(b.bucket.clone(), rgb_for_index(idx));
    }

    let total_str = format_duration_compact(summary.total_seconds);
    widgets.st_total_label.set_text(&total_str);
    if is_today {
        widgets.st_badge.set_text(&total_str);
    } else {
        widgets
            .st_badge
            .set_text(&format!("{} · {}", selected_date.format("%m-%d"), total_str));
    }

    let date_label = if is_today {
        format!("{} · 今天", selected_date.format("%m-%d"))
    } else if today.pred_opt() == Some(selected_date) {
        format!("{} · 昨天", selected_date.format("%m-%d"))
    } else {
        selected_date.format("%Y-%m-%d").to_string()
    };
    widgets.st_date_btn.set_label(&date_label);
    widgets.st_next_btn.set_sensitive(!is_today);

    let prefix = if is_today { "今日活跃" } else { "当日活跃" };
    let range_text = if day_start_hour == 0 {
        format!("{prefix} · 00:00 → 24:00")
    } else {
        format!("{prefix} · {day_start_hour:02}:00 → 次日 {day_start_hour:02}:00")
    };
    widgets.st_total_hint.set_text(&range_text);

    {
        let mut s = state.borrow_mut();
        s.summary = summary.clone();
        s.bucket_colors = colors.clone();
        if is_today {
            s.today_total_seconds = summary.total_seconds;
        }
    }

    widgets.st_timeline.queue_draw();

    // 重建颜色图例 + 当日汇总时长
    clear_box(&widgets.st_legend_list);
    if summary.buckets.is_empty() {
        let hint_text = if is_today {
            "今天暂无活跃窗口记录（后台 `reminder daemon` 启动后自动采集）"
        } else {
            "该日暂无屏幕使用时间留档"
        };
        let empty = Label::new(Some(hint_text));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        empty.set_wrap(true);
        widgets.st_legend_list.append(&empty);
        return;
    }

    let max_secs = summary.buckets.first().map(|b| b.seconds.max(1)).unwrap_or(1) as f64;
    let total_f = summary.total_seconds.max(1) as f64;

    for (idx, b) in summary.buckets.iter().take(10).enumerate() {
        let rgb = colors.get(&b.bucket).copied().unwrap_or_else(|| rgb_for_index(idx));
        let hex = hex_for_rgb(rgb);
        let pct = (b.seconds as f64 / total_f) * 100.0;
        let ratio = (b.seconds as f64 / max_secs).clamp(0.02, 1.0);

        let row = GtkBox::new(Orientation::Horizontal, 8);
        row.add_css_class("legend-row");

        let swatch = DrawingArea::new();
        swatch.set_content_width(12);
        swatch.set_content_height(12);
        swatch.set_valign(Align::Center);
        swatch.set_draw_func(move |_, cr, w, h| {
            rounded_rect(cr, 0.0, 0.0, w as f64, h as f64, 3.0);
            cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
            let _ = cr.fill();
        });

        let name = Label::new(Some(&b.bucket));
        name.add_css_class("legend-name");
        name.set_width_chars(13);
        name.set_max_width_chars(16);
        name.set_xalign(0.0);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let bar = DrawingArea::new();
        bar.set_hexpand(true);
        bar.set_content_height(10);
        bar.set_valign(Align::Center);
        bar.set_draw_func(move |_, cr, w, h| {
            let wf = w as f64;
            let hf = h as f64;
            rounded_rect(cr, 0.0, 0.0, wf, hf, 4.0);
            cr.set_source_rgba(0.149, 0.176, 0.196, 1.0); // #262d32
            let _ = cr.fill();

            let fw = (wf * ratio).max(4.0);
            rounded_rect(cr, 0.0, 0.0, fw, hf, 4.0);
            cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
            let _ = cr.fill();
        });

        let dur = Label::new(Some(&format!(
            "{}  ({:.0}%)",
            format_duration_compact(b.seconds),
            pct
        )));
        dur.add_css_class("legend-dur");
        dur.set_width_chars(12);
        dur.set_xalign(1.0);
        dur.set_tooltip_text(Some(&format!("{}: {} ({})", b.bucket, format_duration_compact(b.seconds), hex)));

        row.append(&swatch);
        row.append(&name);
        row.append(&bar);
        row.append(&dur);
        widgets.st_legend_list.append(&row);
    }
}

fn draw_timeline(cr: &gtk4::cairo::Context, width: f64, height: f64, state: &SharedUi) {
    if width <= 8.0 || height <= 20.0 {
        return;
    }
    let bar_x = 0.0;
    let bar_y = 10.0;
    let bar_w = width;
    let bar_h = 30.0;
    let radius = 6.0;

    // 1. 深色底槽（锁屏/空闲时段）
    rounded_rect(cr, bar_x, bar_y, bar_w, bar_h, radius);
    cr.set_source_rgb(0.149, 0.176, 0.196); // #262d32
    let _ = cr.fill();

    // 2. 裁剪到圆角长条内部绘制各时段色块与参考格线
    let _ = cr.save();
    rounded_rect(cr, bar_x, bar_y, bar_w, bar_h, radius);
    cr.clip();

    // 6/12/18 辅助竖线
    cr.set_source_rgba(0.478, 0.518, 0.471, 0.18);
    cr.set_line_width(1.0);
    for hour in [6, 12, 18] {
        let x = bar_x + (hour as f64 / 24.0) * bar_w;
        cr.move_to(x, bar_y);
        cr.line_to(x, bar_y + bar_h);
        let _ = cr.stroke();
    }

    // 活跃时段色块
    for seg in &state.summary.segments {
        let x0 = bar_x + (seg.start_sec_of_day / 86_400.0) * bar_w;
        let x1 = bar_x + (seg.end_sec_of_day / 86_400.0) * bar_w;
        let seg_w = (x1 - x0).max(2.0);
        let rgb = state
            .bucket_colors
            .get(&seg.bucket)
            .copied()
            .unwrap_or(PALETTE[PALETTE.len() - 1]);
        cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
        cr.rectangle(x0, bar_y, seg_w, bar_h);
        let _ = cr.fill();
    }
    let _ = cr.restore();

    // 长条边框
    rounded_rect(cr, bar_x + 0.5, bar_y + 0.5, bar_w - 1.0, bar_h - 1.0, radius);
    cr.set_source_rgba(0.478, 0.518, 0.471, 0.35);
    cr.set_line_width(1.0);
    let _ = cr.stroke();

    // 3. 当前时刻细标线（仅查看今天时绘制）
    let start_h = state.config.day_start_hour();
    let today = logical_today(start_h);
    if state.selected_st_date == today {
        let now_ts = Local::now().timestamp();
        let (day_start, day_end) = logical_day_bounds(today, start_h);
        let span = (day_end - day_start).max(1) as f64;
        let now_sec = (((now_ts - day_start) as f64 / span) * 86_400.0).clamp(0.0, 86_400.0);
        let now_x = (bar_x + (now_sec / 86_400.0) * bar_w).clamp(bar_x + 1.0, bar_x + bar_w - 1.0);
        cr.set_source_rgba(0.827, 0.776, 0.667, 0.92); // #d3c6aa
        cr.set_line_width(1.5);
        cr.move_to(now_x, bar_y - 4.0);
        cr.line_to(now_x, bar_y + bar_h + 3.0);
        let _ = cr.stroke();
        cr.arc(now_x, bar_y - 5.0, 2.5, 0.0, std::f64::consts::TAU);
        cr.set_source_rgb(0.655, 0.753, 0.502); // #a7c080
        let _ = cr.fill();
    }

    // 4. 底部刻度线与小时标签（例如 06, 12, 18, 00, 06）
    for offset_h in [3, 9, 15, 21] {
        let x = bar_x + (offset_h as f64 / 24.0) * bar_w;
        cr.set_source_rgba(0.522, 0.573, 0.537, 0.35);
        cr.set_line_width(1.0);
        cr.move_to(x, bar_y + bar_h + 1.0);
        cr.line_to(x, bar_y + bar_h + 4.0);
        let _ = cr.stroke();
    }

    cr.select_font_face(
        "JetBrains Sans",
        gtk4::cairo::FontSlant::Normal,
        gtk4::cairo::FontWeight::Bold,
    );
    cr.set_font_size(12.5);
    for offset_h in [0u32, 6, 12, 18, 24] {
        let x = bar_x + (offset_h as f64 / 24.0) * bar_w;
        cr.set_source_rgba(0.522, 0.573, 0.537, 0.85); // #859289
        cr.set_line_width(1.0);
        cr.move_to(x, bar_y + bar_h + 1.0);
        cr.line_to(x, bar_y + bar_h + 7.0);
        let _ = cr.stroke();

        let display_h = if start_h == 0 && offset_h == 24 {
            24
        } else {
            (start_h + offset_h) % 24
        };
        let label = format!("{display_h:02}");
        if let Ok(ext) = cr.text_extents(&label) {
            let tx = match offset_h {
                0 => x + 1.0,
                24 => x - ext.width() - 1.0,
                _ => x - ext.width() / 2.0,
            };
            cr.move_to(tx, bar_y + bar_h + 22.0);
            let _ = cr.show_text(&label);
        }
    }
}

fn rounded_rect(cr: &gtk4::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let deg = std::f64::consts::PI / 180.0;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -90.0 * deg, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, 90.0 * deg);
    cr.arc(x + r, y + h - r, r, 90.0 * deg, 180.0 * deg);
    cr.arc(x + r, y + r, r, 180.0 * deg, 270.0 * deg);
    cr.close_path();
}

fn timeline_tooltip_text(
    x: f64,
    width: f64,
    summary: &DaySummary,
    day_start_hour: u32,
) -> String {
    let sec = ((x / width) * 86_400.0).clamp(0.0, 86_400.0);
    let tol_sec = (3.0 / width) * 86_400.0;
    if let Some(seg) = find_segment_at(sec, tol_sec, &summary.segments) {
        let start = format_sec_hhmm(seg.start_sec_of_day, day_start_hour);
        let end = format_sec_hhmm(seg.end_sec_of_day, day_start_hour);
        let dur = format_duration_compact((seg.end_ts - seg.start_ts).max(1));
        let title_trimmed = truncate_chars(&seg.title, 64);
        if title_trimmed.is_empty() {
            format!("{start} – {end} ({dur}) · {}", seg.bucket)
        } else {
            format!("{start} – {end} ({dur}) · {}\n{title_trimmed}", seg.bucket)
        }
    } else {
        format!("{} · 空闲 / 锁屏", format_sec_hhmm(sec, day_start_hour))
    }
}

fn find_segment_at(
    sec: f64,
    tol_sec: f64,
    segments: &[TimelineSegment],
) -> Option<&TimelineSegment> {
    segments
        .iter()
        .find(|seg| sec >= seg.start_sec_of_day && sec <= seg.end_sec_of_day)
        .or_else(|| {
            segments
                .iter()
                .find(|seg| sec >= seg.start_sec_of_day - tol_sec && sec <= seg.end_sec_of_day + tol_sec)
        })
}

fn format_sec_hhmm(sec: f64, day_start_hour: u32) -> String {
    let offset_mins = (sec.clamp(0.0, 86_400.0) / 60.0).round() as u32;
    let start_h = day_start_hour % 24;
    if start_h == 0 && offset_mins >= 24 * 60 {
        return "24:00".to_string();
    }
    let total_mins = (start_h * 60 + offset_mins) % (24 * 60);
    let h = total_mins / 60;
    let m = total_mins % 60;
    format!("{h:02}:{m:02}")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        trimmed.to_string()
    } else {
        let mut out: String = trimmed.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn refresh_plan(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    state.borrow_mut().plan_flushes.clear();
    let (trails_dir, day_start_hour, edit_mode) = {
        let s = state.borrow();
        (
            s.config.resolved_trails_dir(),
            s.config.day_start_hour(),
            s.edit_mode,
        )
    };
    let today = logical_today(day_start_hour);
    let routines = RoutinesFile::load(&trails_dir)
        .map(|r| r.items)
        .unwrap_or_default();
    let daily = DailyFile::load_or_create(&trails_dir, today, &routines).ok();
    let events = EventsFile::load(&trails_dir).ok();
    let prev_items = previous_day_incomplete_focus(&trails_dir, today).unwrap_or_default();

    // Update section dropdown in pool add row (strip parenthetical notes so dropdown stays compact)
    if let Some(ev) = &events {
        let secs = ev.sections();
        let prev_sel = widgets.plan_section_dropdown.selected();
        let display_labels: Vec<String> = secs
            .iter()
            .map(|sec| {
                let short = sec
                    .split(['（', '('])
                    .next()
                    .unwrap_or(sec)
                    .trim();
                truncate_chars(short, 12)
            })
            .collect();
        let refs: Vec<&str> = display_labels.iter().map(String::as_str).collect();
        let model = StringList::new(&refs);
        widgets.plan_section_dropdown.set_model(Some(&model));
        if (prev_sel as usize) < secs.len() {
            widgets.plan_section_dropdown.set_selected(prev_sel);
        }
        *widgets.plan_section_names.borrow_mut() = secs;
    }

    // Focus list
    clear_box(&widgets.plan_focus_list);
    let focus_items = daily.as_ref().map(DailyFile::focus_items).unwrap_or_default();
    if focus_items.is_empty() {
        let empty = Label::new(Some("还没有今日聚焦任务，从下方事件池点「+ 加入」或手动输入。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.plan_focus_list.append(&empty);
    } else {
        for item in focus_items {
            let row = GtkBox::new(Orientation::Horizontal, 6);
            row.add_css_class("item-row");
            if item.checked {
                row.add_css_class("item-done");
            }

            if edit_mode {
                let cb = CheckButton::new();
                cb.set_active(item.checked);
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    let row_c = row.clone();
                    cb.connect_toggled(move |btn| {
                        flush_inline_edits(&st);
                        let checked = btn.is_active();
                        if with_today_daily(&st.borrow(), |d| {
                            d.set_task_checked(li, checked);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_check_lists(&st, &w);
                            if checked {
                                row_c.add_css_class("item-done");
                            } else {
                                row_c.remove_css_class("item-done");
                            }
                        }
                    });
                }

                let entry = Entry::new();
                entry.add_css_class("inline-edit");
                entry.set_text(&item.text);
                entry.set_hexpand(true);
                {
                    let st = state.clone();
                    let li = item.line_index;
                    bind_inline_auto_save(
                        state,
                        FlushScope::Plan,
                        &entry,
                        item.text.clone(),
                        false,
                        move |_, new_txt| {
                            with_today_daily(&st.borrow(), |d| {
                                d.edit_focus(li, new_txt);
                                d.save()
                            })
                            .is_ok()
                        },
                    );
                }

                let del_btn = make_icon_button(
                    "window-close-symbolic",
                    18,
                    "icon-danger-btn",
                    "从今日聚焦移除",
                );
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    del_btn.connect_clicked(move |_| {
                        flush_inline_edits(&st);
                        if with_today_daily(&st.borrow(), |d| {
                            d.remove_focus(li);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_all(&st, &w);
                        }
                    });
                }

                row.append(&cb);
                row.append(&entry);
                row.append(&del_btn);
            } else {
                let cb = make_check_button(&item.text, item.checked);
                cb.set_hexpand(true);
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    let row_c = row.clone();
                    cb.connect_toggled(move |btn| {
                        let checked = btn.is_active();
                        if with_today_daily(&st.borrow(), |d| {
                            d.set_task_checked(li, checked);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_check_lists(&st, &w);
                            if checked {
                                row_c.add_css_class("item-done");
                            } else {
                                row_c.remove_css_class("item-done");
                            }
                        }
                    });
                }

                let del_btn = make_icon_button(
                    "window-close-symbolic",
                    18,
                    "icon-danger-btn",
                    "从今日聚焦移除",
                );
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    del_btn.connect_clicked(move |_| {
                        if with_today_daily(&st.borrow(), |d| {
                            d.remove_focus(li);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_all(&st, &w);
                        }
                    });
                }

                row.append(&cb);
                row.append(&del_btn);
            }
            widgets.plan_focus_list.append(&row);
        }
    }

    // Pool list: 前一天未完成 + events.md 未完成
    clear_box(&widgets.plan_pool_list);
    let mut rendered_any = false;

    if !prev_items.is_empty() {
        let prev_date = prev_items[0].date.format("%m-%d").to_string();
        let hdr = Label::new(Some(&format!("前一天未完成（{prev_date}）")));
        hdr.add_css_class("subsection-title");
        hdr.add_css_class("warn");
        hdr.set_halign(Align::Start);
        widgets.plan_pool_list.append(&hdr);

        for item in prev_items {
            rendered_any = true;
            append_pool_row(
                &widgets.plan_pool_list,
                &item.text,
                None,
                false,
                state.clone(),
                widgets.clone(),
            );
        }
    }

    if let Some(ev) = events {
        let incomplete = ev.incomplete_items();
        if edit_mode {
            let headings = ev.headings();
            let mut rendered_lines: Vec<usize> = Vec::new();
            for h in &headings {
                rendered_any = true;
                let sec_row = GtkBox::new(Orientation::Horizontal, 6);
                sec_row.set_margin_top(6);
                sec_row.set_margin_bottom(2);
                if h.level == 3 {
                    sec_row.set_margin_start(14);
                }
                let h_entry = Entry::new();
                h_entry.add_css_class("inline-heading-edit");
                h_entry.set_text(&h.title);
                h_entry.set_hexpand(true);
                {
                    let st = state.clone();
                    let li = h.line_index;
                    bind_inline_auto_save(
                        state,
                        FlushScope::Plan,
                        &h_entry,
                        h.title.clone(),
                        false,
                        move |_, new_title| {
                            let td = st.borrow().config.resolved_trails_dir();
                            if let Ok(mut ev_f) = EventsFile::load(&td) {
                                return ev_f.edit_heading_by_line(li, new_title)
                                    && ev_f.save().is_ok();
                            }
                            false
                        },
                    );
                }
                let del_sec = make_icon_button(
                    "window-close-symbolic",
                    18,
                    "icon-danger-btn",
                    "删除此分组及其下条目",
                );
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = h.line_index;
                    del_sec.connect_clicked(move |_| {
                        flush_inline_edits(&st);
                        let td = st.borrow().config.resolved_trails_dir();
                        if let Ok(mut ev_f) = EventsFile::load(&td) {
                            if ev_f.remove_heading_section_by_line(li) && ev_f.save().is_ok() {
                                refresh_all(&st, &w);
                            }
                        }
                    });
                }
                sec_row.append(&h_entry);
                sec_row.append(&del_sec);
                widgets.plan_pool_list.append(&sec_row);

                for item in incomplete.iter().filter(|it| it.section == h.full_section) {
                    rendered_lines.push(item.line_index);
                    append_pool_row(
                        &widgets.plan_pool_list,
                        &item.text,
                        Some(item.line_index),
                        true,
                        state.clone(),
                        widgets.clone(),
                    );
                }
            }
            for item in &incomplete {
                if !rendered_lines.contains(&item.line_index) {
                    rendered_any = true;
                    append_pool_row(
                        &widgets.plan_pool_list,
                        &item.text,
                        Some(item.line_index),
                        true,
                        state.clone(),
                        widgets.clone(),
                    );
                }
            }

            // 编辑模式支持新建 events.md 分组
            let new_sec_row = GtkBox::new(Orientation::Horizontal, 6);
            new_sec_row.set_margin_top(6);
            let new_sec_entry = Entry::new();
            new_sec_entry.set_placeholder_text(Some("新建事件池分组标题…"));
            new_sec_entry.set_hexpand(true);
            let new_sec_btn = Button::with_label("+ 新组");
            new_sec_btn.add_css_class("action-btn");
            let do_add_sec = {
                let st = state.clone();
                let w = widgets.clone();
                let e = new_sec_entry.clone();
                Rc::new(move || {
                    flush_inline_edits(&st);
                    let txt = e.text().trim().to_string();
                    if txt.is_empty() {
                        return;
                    }
                    let td = st.borrow().config.resolved_trails_dir();
                    if let Ok(mut ev_f) = EventsFile::load(&td) {
                        if ev_f.add_section(&txt) && ev_f.save().is_ok() {
                            refresh_all(&st, &w);
                        }
                    }
                })
            };
            {
                let f = do_add_sec.clone();
                new_sec_btn.connect_clicked(move |_| f());
            }
            new_sec_entry.connect_activate(move |_| do_add_sec());
            new_sec_row.append(&new_sec_entry);
            new_sec_row.append(&new_sec_btn);
            widgets.plan_pool_list.append(&new_sec_row);
        } else {
            let mut last_section = String::new();
            for item in incomplete {
                rendered_any = true;
                if item.section != last_section {
                    last_section = item.section.clone();
                    let hdr = Label::new(Some(&last_section));
                    hdr.add_css_class("subsection-title");
                    hdr.set_halign(Align::Start);
                    widgets.plan_pool_list.append(&hdr);
                }
                append_pool_row(
                    &widgets.plan_pool_list,
                    &item.text,
                    Some(item.line_index),
                    false,
                    state.clone(),
                    widgets.clone(),
                );
            }
        }
    }

    if !rendered_any {
        let empty = Label::new(Some("事件池暂无未完成条目。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.plan_pool_list.append(&empty);
    }
}

fn enter_inline_edit<F, C>(row: &GtkBox, initial_text: &str, on_save: F, on_cancel: C)
where
    F: Fn(String) + 'static,
    C: Fn() + 'static,
{
    clear_box(row);
    let entry = Entry::new();
    entry.set_text(initial_text);
    entry.set_hexpand(true);

    let save_btn = Button::with_label("保存");
    save_btn.add_css_class("action-btn");
    let cancel_btn = Button::with_label("取消");
    cancel_btn.add_css_class("icon-subtle-btn");

    let on_save = Rc::new(on_save);
    {
        let e = entry.clone();
        let cb = on_save.clone();
        save_btn.connect_clicked(move |_| {
            let txt = e.text().trim().to_string();
            if !txt.is_empty() {
                cb(txt);
            }
        });
    }
    {
        let e = entry.clone();
        let cb = on_save.clone();
        entry.connect_activate(move |_| {
            let txt = e.text().trim().to_string();
            if !txt.is_empty() {
                cb(txt);
            }
        });
    }
    cancel_btn.connect_clicked(move |_| on_cancel());

    row.append(&entry);
    row.append(&save_btn);
    row.append(&cancel_btn);
    entry.grab_focus();
    entry.set_position(-1);
}

fn append_pool_row(
    parent: &GtkBox,
    text: &str,
    event_line_index: Option<usize>,
    edit_mode: bool,
    state: Rc<RefCell<SharedUi>>,
    widgets: UiWidgets,
) {
    let row = GtkBox::new(Orientation::Horizontal, 6);
    row.add_css_class("item-row");
    let current_text = Rc::new(RefCell::new(text.to_string()));

    if let Some(li) = event_line_index.filter(|_| edit_mode) {
        let entry = Entry::new();
        entry.add_css_class("inline-edit");
        entry.set_text(text);
        entry.set_hexpand(true);
        {
            let st = state.clone();
            let cur_t = current_text.clone();
            bind_inline_auto_save(
                &state,
                FlushScope::Plan,
                &entry,
                text.to_string(),
                false,
                move |_, new_txt| {
                    let td = st.borrow().config.resolved_trails_dir();
                    if let Ok(mut ev) = EventsFile::load(&td) {
                        if ev.edit_item(li, new_txt) && ev.save().is_ok() {
                            *cur_t.borrow_mut() = new_txt.to_string();
                            return true;
                        }
                    }
                    false
                },
            );
        }
        row.append(&entry);
    } else {
        let lbl = Label::new(Some(text));
        lbl.set_hexpand(true);
        lbl.set_xalign(0.0);
        lbl.set_wrap(true);
        row.append(&lbl);
    }

    let add_btn = Button::with_label("+ 加入");
    add_btn.add_css_class("pool-add-btn");
    {
        let cur_t = current_text.clone();
        let st = state.clone();
        let w = widgets.clone();
        add_btn.connect_clicked(move |_| {
            flush_inline_edits(&st);
            let txt = cur_t.borrow().clone();
            if with_today_daily(&st.borrow(), |d| {
                let exists = d.focus_items().iter().any(|it| it.text.trim() == txt.trim());
                if !exists {
                    d.add_focus(&txt);
                    return d.save();
                }
                Ok(())
            })
            .is_ok()
            {
                refresh_all(&st, &w);
            }
        });
    }
    row.append(&add_btn);

    if edit_mode {
        if let Some(li) = event_line_index {
            let del_btn = make_icon_button(
                "window-close-symbolic",
                18,
                "icon-danger-btn",
                "从 events.md 删除此条目",
            );
            {
                let st = state.clone();
                let w = widgets.clone();
                del_btn.connect_clicked(move |_| {
                    flush_inline_edits(&st);
                    let td = st.borrow().config.resolved_trails_dir();
                    if let Ok(mut ev) = EventsFile::load(&td) {
                        if ev.remove_item(li) && ev.save().is_ok() {
                            refresh_all(&st, &w);
                        }
                    }
                });
            }
            row.append(&del_btn);
        }
    }

    parent.append(&row);
}

#[derive(Clone, Copy)]
enum FlushScope {
    Plan,
    Check,
}

fn flush_inline_edits(state: &Rc<RefCell<SharedUi>>) {
    let flushes: Vec<Rc<dyn Fn()>> = {
        let s = state.borrow();
        let mut all = Vec::with_capacity(
            s.plan_flushes.len() + s.check_flushes.len() + s.record_flushes.len(),
        );
        all.extend(s.plan_flushes.iter().cloned());
        all.extend(s.check_flushes.iter().cloned());
        all.extend(s.record_flushes.iter().cloned());
        all
    };
    for f in flushes {
        f();
    }
}

/// 绑定内联输入框的自动保存（回车 / 失焦 / 完成编辑 / 关闭窗口均自动写盘，不重建列表不丢焦点）。
fn bind_inline_auto_save<F>(
    state: &Rc<RefCell<SharedUi>>,
    scope: FlushScope,
    entry: &Entry,
    initial: String,
    allow_empty: bool,
    on_commit: F,
) where
    F: Fn(&str, &str) -> bool + 'static,
{
    let last_saved = Rc::new(RefCell::new(initial));
    let on_commit = Rc::new(on_commit);
    let e_c = entry.clone();
    let ls_c = last_saved.clone();
    let oc_c = on_commit.clone();

    let save_if_dirty: Rc<dyn Fn()> = Rc::new(move || {
        let cur = e_c.text().trim().to_string();
        if cur.is_empty() && !allow_empty {
            return;
        }
        let prev = ls_c.borrow().clone();
        if cur == prev {
            return;
        }
        if oc_c(&prev, &cur) {
            *ls_c.borrow_mut() = cur;
        }
    });

    {
        let f = save_if_dirty.clone();
        entry.connect_activate(move |_| f());
    }
    let focus_ctrl = EventControllerFocus::new();
    {
        let f = save_if_dirty.clone();
        focus_ctrl.connect_leave(move |_| f());
    }
    entry.add_controller(focus_ctrl);
    let mut s = state.borrow_mut();
    match scope {
        FlushScope::Plan => s.plan_flushes.push(save_if_dirty),
        FlushScope::Check => s.check_flushes.push(save_if_dirty),
    }
}

fn refresh_check_lists(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    state.borrow_mut().check_flushes.clear();
    let (trails_dir, day_start_hour, edit_mode) = {
        let s = state.borrow();
        (
            s.config.resolved_trails_dir(),
            s.config.day_start_hour(),
            s.edit_mode,
        )
    };

    let today = logical_today(day_start_hour);
    let routines = RoutinesFile::load(&trails_dir)
        .map(|r| r.items)
        .unwrap_or_default();
    let daily = DailyFile::load_or_create(&trails_dir, today, &routines).ok();

    // 今日聚焦任务
    clear_box(&widgets.tasks_list);
    let focus = daily.as_ref().map(DailyFile::focus_items).unwrap_or_default();
    let done_focus = focus.iter().filter(|t| t.checked).count();
    widgets
        .tasks_badge
        .set_text(&format!("{done_focus}/{}", focus.len()));
    if focus.is_empty() {
        let empty = Label::new(Some("今天还没选聚焦任务，去「计划」页挑几条或开启编辑模式新增。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.tasks_list.append(&empty);
    } else {
        for item in focus {
            let row = GtkBox::new(Orientation::Horizontal, 6);
            row.add_css_class("item-row");
            if item.checked {
                row.add_css_class("item-done");
            }

            if edit_mode {
                let cb = CheckButton::new();
                cb.set_active(item.checked);
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    cb.connect_toggled(move |btn| {
                        flush_inline_edits(&st);
                        let checked = btn.is_active();
                        if with_today_daily(&st.borrow(), |d| {
                            d.set_task_checked(li, checked);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_check_lists(&st, &w);
                            refresh_plan(&st, &w);
                        }
                    });
                }

                let entry = Entry::new();
                entry.add_css_class("inline-edit");
                entry.set_text(&item.text);
                entry.set_hexpand(true);
                {
                    let st = state.clone();
                    let li = item.line_index;
                    bind_inline_auto_save(state, FlushScope::Check, &entry, item.text.clone(), false, move |_, new_txt| {
                        with_today_daily(&st.borrow(), |d| {
                            d.edit_focus(li, new_txt);
                            d.save()
                        })
                        .is_ok()
                    });
                }

                let del_btn = make_icon_button(
                    "window-close-symbolic",
                    18,
                    "icon-danger-btn",
                    "删除此条今日聚焦",
                );
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    del_btn.connect_clicked(move |_| {
                        flush_inline_edits(&st);
                        if with_today_daily(&st.borrow(), |d| {
                            d.remove_focus(li);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_all(&st, &w);
                        }
                    });
                }

                row.append(&cb);
                row.append(&entry);
                row.append(&del_btn);
            } else {
                let cb = make_check_button(&item.text, item.checked);
                cb.set_hexpand(true);
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    cb.connect_toggled(move |btn| {
                        let checked = btn.is_active();
                        if with_today_daily(&st.borrow(), |d| {
                            d.set_task_checked(li, checked);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_check_lists(&st, &w);
                            refresh_plan(&st, &w);
                        }
                    });
                }
                row.append(&cb);
            }
            widgets.tasks_list.append(&row);
        }
    }
    if edit_mode {
        let add_row = GtkBox::new(Orientation::Horizontal, 6);
        add_row.set_margin_top(4);
        let entry = Entry::new();
        entry.set_placeholder_text(Some("新增一条今日聚焦…"));
        entry.set_hexpand(true);
        let add_btn = Button::with_label("添加");
        add_btn.add_css_class("action-btn");
        let do_add = {
            let st = state.clone();
            let w = widgets.clone();
            let e = entry.clone();
            Rc::new(move || {
                flush_inline_edits(&st);
                let txt = e.text().trim().to_string();
                if txt.is_empty() {
                    return;
                }
                if with_today_daily(&st.borrow(), |d| {
                    d.add_focus(&txt);
                    d.save()
                })
                .is_ok()
                {
                    refresh_all(&st, &w);
                }
            })
        };
        {
            let f = do_add.clone();
            add_btn.connect_clicked(move |_| f());
        }
        entry.connect_activate(move |_| do_add());
        add_row.append(&entry);
        add_row.append(&add_btn);
        widgets.tasks_list.append(&add_row);
    }

    // 每日日常（编辑模式直接变为输入框，自动同步 routines.md 与今日 daily）
    clear_box(&widgets.routines_list);
    let r_items = daily.as_ref().map(DailyFile::routine_items).unwrap_or_default();
    let done_r = r_items.iter().filter(|t| t.checked).count();
    widgets
        .routines_badge
        .set_text(&format!("{done_r}/{}", r_items.len()));
    if r_items.is_empty() {
        let empty = Label::new(Some("暂无日常项（可开启编辑模式新增）。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.routines_list.append(&empty);
    } else {
        for item in r_items {
            let row = GtkBox::new(Orientation::Horizontal, 6);
            row.add_css_class("item-row");
            if item.checked {
                row.add_css_class("item-done");
            }

            if edit_mode {
                let cb = CheckButton::new();
                cb.set_active(item.checked);
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    cb.connect_toggled(move |btn| {
                        flush_inline_edits(&st);
                        let checked = btn.is_active();
                        if with_today_daily(&st.borrow(), |d| {
                            d.set_task_checked(li, checked);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_check_lists(&st, &w);
                        }
                    });
                }

                let entry = Entry::new();
                entry.add_css_class("inline-edit");
                entry.set_text(&item.text);
                entry.set_hexpand(true);
                let current_text = Rc::new(RefCell::new(item.text.clone()));
                {
                    let st = state.clone();
                    let li = item.line_index;
                    let cur_t = current_text.clone();
                    bind_inline_auto_save(state, FlushScope::Check, &entry, item.text.clone(), false, move |old_txt, new_txt| {
                        let td = st.borrow().config.resolved_trails_dir();
                        if let Ok(mut rf) = RoutinesFile::load(&td) {
                            if rf.edit_item_by_text(old_txt, new_txt) {
                                let _ = rf.save();
                            }
                        }
                        let ok = with_today_daily(&st.borrow(), |d| {
                            d.edit_routine(li, new_txt);
                            d.save()
                        })
                        .is_ok();
                        if ok {
                            *cur_t.borrow_mut() = new_txt.to_string();
                        }
                        ok
                    });
                }

                let del_btn = make_icon_button(
                    "window-close-symbolic",
                    18,
                    "icon-danger-btn",
                    "删除此条每日日常（同步 routines.md 与今日）",
                );
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    let cur_t = current_text.clone();
                    del_btn.connect_clicked(move |_| {
                        flush_inline_edits(&st);
                        let txt_to_del = cur_t.borrow().clone();
                        let td = st.borrow().config.resolved_trails_dir();
                        if let Ok(mut rf) = RoutinesFile::load(&td) {
                            if rf.remove_item_by_text(&txt_to_del) {
                                let _ = rf.save();
                            }
                        }
                        let _ = with_today_daily(&st.borrow(), |d| {
                            d.remove_routine(li);
                            d.save()
                        });
                        refresh_all(&st, &w);
                    });
                }

                row.append(&cb);
                row.append(&entry);
                row.append(&del_btn);
            } else {
                let cb = make_check_button(&item.text, item.checked);
                cb.set_hexpand(true);
                {
                    let st = state.clone();
                    let w = widgets.clone();
                    let li = item.line_index;
                    cb.connect_toggled(move |btn| {
                        let checked = btn.is_active();
                        if with_today_daily(&st.borrow(), |d| {
                            d.set_task_checked(li, checked);
                            d.save()
                        })
                        .is_ok()
                        {
                            refresh_check_lists(&st, &w);
                        }
                    });
                }
                row.append(&cb);
            }
            widgets.routines_list.append(&row);
        }
    }
    if edit_mode {
        let add_row = GtkBox::new(Orientation::Horizontal, 6);
        add_row.set_margin_top(4);
        let entry = Entry::new();
        entry.set_placeholder_text(Some("新增每日日常（写入 routines.md 与今日）…"));
        entry.set_hexpand(true);
        let add_btn = Button::with_label("添加");
        add_btn.add_css_class("action-btn");
        let do_add = {
            let st = state.clone();
            let w = widgets.clone();
            let e = entry.clone();
            Rc::new(move || {
                flush_inline_edits(&st);
                let txt = e.text().trim().to_string();
                if txt.is_empty() {
                    return;
                }
                let td = st.borrow().config.resolved_trails_dir();
                if let Ok(mut rf) = RoutinesFile::load(&td) {
                    if rf.add_item(&txt) {
                        let _ = rf.save();
                    }
                }
                let _ = with_today_daily(&st.borrow(), |d| {
                    d.add_routine(&txt);
                    d.save()
                });
                refresh_all(&st, &w);
            })
        };
        {
            let f = do_add.clone();
            add_btn.connect_clicked(move |_| f());
        }
        entry.connect_activate(move |_| do_add());
        add_row.append(&entry);
        add_row.append(&add_btn);
        widgets.routines_list.append(&add_row);
    }

    // RSIP 国策树（编辑模式：冻结状态、国策链标题、每个节点内容全为直接输入框）
    clear_box(&widgets.policies_list);
    match PoliciesFile::load(&trails_dir) {
        Ok(policies) => {
            let done_p = policies.nodes.iter().filter(|n| n.checked).count();
            widgets
                .policies_badge
                .set_text(&format!("{done_p}/{}", policies.nodes.len()));

            let freeze = policies.freeze_status.trim();
            widgets
                .policies_freeze_label
                .set_text(&format!("当前冻结：{freeze}"));
            widgets.policies_freeze_label.set_visible(!edit_mode);
            if freeze != "无" && !freeze.is_empty() {
                widgets.policies_freeze_label.add_css_class("active");
            } else {
                widgets.policies_freeze_label.remove_css_class("active");
            }

            let notice = state.borrow().prune_notice.clone();
            if let Some(notice) = notice {
                widgets.policies_prune_label.set_text(&notice);
                widgets.policies_prune_label.set_visible(true);
            } else {
                widgets.policies_prune_label.set_visible(false);
            }

            if edit_mode {
                let freeze_row = GtkBox::new(Orientation::Horizontal, 6);
                freeze_row.set_margin_bottom(6);
                let f_lbl = Label::new(Some("当前冻结"));
                f_lbl.add_css_class("muted-label");
                let f_init = if freeze == "无" {
                    String::new()
                } else {
                    freeze.to_string()
                };
                let f_entry = Entry::new();
                f_entry.add_css_class("inline-edit");
                f_entry.set_text(&f_init);
                f_entry.set_placeholder_text(Some("留空表示无冻结，例如：晚间链冻到 12-26"));
                f_entry.set_hexpand(true);
                {
                    let st = state.clone();
                    bind_inline_auto_save(state, FlushScope::Check, &f_entry, f_init, true, move |_, new_val| {
                        let td = st.borrow().config.resolved_trails_dir();
                        if let Ok(mut pf) = PoliciesFile::load(&td) {
                            pf.set_freeze_status(new_val);
                            return pf.save().is_ok();
                        }
                        false
                    });
                }
                freeze_row.append(&f_lbl);
                freeze_row.append(&f_entry);
                widgets.policies_list.append(&freeze_row);
            }

            // 按 section 渲染（编辑模式连空链也能显示和改标题）
            let mut rendered_node_lines: Vec<usize> = Vec::new();
            for sec in &policies.sections_meta {
                if edit_mode {
                    let sec_row = GtkBox::new(Orientation::Horizontal, 6);
                    sec_row.set_margin_top(8);
                    sec_row.set_margin_bottom(3);
                    let sec_entry = Entry::new();
                    sec_entry.add_css_class("inline-heading-edit");
                    sec_entry.set_text(&sec.title);
                    sec_entry.set_hexpand(true);
                    {
                        let st = state.clone();
                        let li = sec.line_index;
                        bind_inline_auto_save(state, FlushScope::Check, &sec_entry, sec.title.clone(), false, move |_, new_title| {
                            let td = st.borrow().config.resolved_trails_dir();
                            if let Ok(mut pf) = PoliciesFile::load(&td) {
                                return pf.edit_section_by_line(li, new_title) && pf.save().is_ok();
                            }
                            false
                        });
                    }
                    let del_sec_btn = make_icon_button(
                        "window-close-symbolic",
                        18,
                        "icon-danger-btn",
                        "删除整条国策链",
                    );
                    {
                        let st = state.clone();
                        let w = widgets.clone();
                        let li = sec.line_index;
                        del_sec_btn.connect_clicked(move |_| {
                            flush_inline_edits(&st);
                            let td = st.borrow().config.resolved_trails_dir();
                            if let Ok(mut pf) = PoliciesFile::load(&td) {
                                if pf.remove_section_by_line(li) && pf.save().is_ok() {
                                    st.borrow_mut().prune_notice = None;
                                    refresh_check_lists(&st, &w);
                                }
                            }
                        });
                    }
                    sec_row.append(&sec_entry);
                    sec_row.append(&del_sec_btn);
                    widgets.policies_list.append(&sec_row);
                } else {
                    let sec_lbl = Label::new(Some(&sec.title));
                    sec_lbl.add_css_class("policy-section-title");
                    sec_lbl.set_halign(Align::Start);
                    widgets.policies_list.append(&sec_lbl);
                }

                for node in policies.nodes.iter().filter(|n| n.section == sec.title) {
                    rendered_node_lines.push(node.line_index);
                    append_policy_node_row(
                        &widgets.policies_list,
                        node,
                        edit_mode,
                        state,
                        widgets,
                    );
                }
            }

            // 兜底渲染不属于任何 H2 链的孤立节点
            for node in &policies.nodes {
                if !rendered_node_lines.contains(&node.line_index) {
                    append_policy_node_row(
                        &widgets.policies_list,
                        node,
                        edit_mode,
                        state,
                        widgets,
                    );
                }
            }

            if edit_mode {
                let sections = policies.sections();
                let short_labels: Vec<String> = sections
                    .iter()
                    .map(|sec| {
                        let short = sec.split(['（', '(']).next().unwrap_or(sec).trim();
                        truncate_chars(short, 10)
                    })
                    .collect();
                let refs: Vec<&str> = short_labels.iter().map(String::as_str).collect();
                let dd = DropDown::new(Some(StringList::new(&refs)), gtk4::Expression::NONE);

                let add_root_row = GtkBox::new(Orientation::Horizontal, 6);
                add_root_row.set_margin_top(8);
                let entry = Entry::new();
                entry.set_placeholder_text(Some("新增根国策节点…"));
                entry.set_hexpand(true);
                let add_btn = Button::with_label("添加");
                add_btn.add_css_class("action-btn");

                let do_add_root = {
                    let st = state.clone();
                    let w = widgets.clone();
                    let e = entry.clone();
                    let dd_c = dd.clone();
                    let secs = sections.clone();
                    Rc::new(move || {
                        flush_inline_edits(&st);
                        let txt = e.text().trim().to_string();
                        if txt.is_empty() {
                            return;
                        }
                        let sec = secs.get(dd_c.selected() as usize).map(String::as_str);
                        let td = st.borrow().config.resolved_trails_dir();
                        if let Ok(mut pf) = PoliciesFile::load(&td) {
                            if pf.add_root_in_section(sec, &txt) && pf.save().is_ok() {
                                st.borrow_mut().prune_notice = None;
                                refresh_check_lists(&st, &w);
                            }
                        }
                    })
                };
                {
                    let f = do_add_root.clone();
                    add_btn.connect_clicked(move |_| f());
                }
                entry.connect_activate(move |_| do_add_root());

                add_root_row.append(&dd);
                add_root_row.append(&entry);
                add_root_row.append(&add_btn);
                widgets.policies_list.append(&add_root_row);

                // 新建国策链
                let add_sec_row = GtkBox::new(Orientation::Horizontal, 6);
                add_sec_row.set_margin_top(4);
                let sec_entry = Entry::new();
                sec_entry.set_placeholder_text(Some("新建一条国策链标题…"));
                sec_entry.set_hexpand(true);
                let sec_add_btn = Button::with_label("+ 新链");
                sec_add_btn.add_css_class("action-btn");
                let do_add_sec = {
                    let st = state.clone();
                    let w = widgets.clone();
                    let e = sec_entry.clone();
                    Rc::new(move || {
                        flush_inline_edits(&st);
                        let txt = e.text().trim().to_string();
                        if txt.is_empty() {
                            return;
                        }
                        let td = st.borrow().config.resolved_trails_dir();
                        if let Ok(mut pf) = PoliciesFile::load(&td) {
                            if pf.add_section(&txt) && pf.save().is_ok() {
                                st.borrow_mut().prune_notice = None;
                                refresh_check_lists(&st, &w);
                            }
                        }
                    })
                };
                {
                    let f = do_add_sec.clone();
                    sec_add_btn.connect_clicked(move |_| f());
                }
                sec_entry.connect_activate(move |_| do_add_sec());
                add_sec_row.append(&sec_entry);
                add_sec_row.append(&sec_add_btn);
                widgets.policies_list.append(&add_sec_row);
            }
        }
        Err(err) => {
            let lbl = Label::new(Some(&format!("读取 policies.md 失败: {err}")));
            lbl.add_css_class("empty-hint");
            widgets.policies_list.append(&lbl);
        }
    }
}

fn append_policy_node_row(
    parent: &GtkBox,
    node: &crate::trails::PolicyNode,
    edit_mode: bool,
    state: &Rc<RefCell<SharedUi>>,
    widgets: &UiWidgets,
) {
    let node_box = GtkBox::new(Orientation::Vertical, 4);
    let row = GtkBox::new(Orientation::Horizontal, 4);
    row.add_css_class("policy-row");
    row.set_margin_start((node.depth as i32) * 18);

    if node.depth > 0 {
        let branch = Label::new(Some("└"));
        branch.add_css_class("tree-branch");
        branch.set_valign(Align::Center);
        row.append(&branch);
    }

    if edit_mode {
        let cb = CheckButton::new();
        cb.set_active(node.checked);
        {
            let st = state.clone();
            let w = widgets.clone();
            let li = node.line_index;
            cb.connect_toggled(move |btn| {
                flush_inline_edits(&st);
                let checked = btn.is_active();
                let td = st.borrow().config.resolved_trails_dir();
                if let Ok(mut pf) = PoliciesFile::load(&td) {
                    let changed = pf.toggle_by_line(li, checked);
                    if pf.save().is_ok() {
                        if !checked && changed > 1 {
                            st.borrow_mut().prune_notice = Some(format!(
                                "已破条剪枝：级联取消 {} 个子节点",
                                changed - 1
                            ));
                        } else {
                            st.borrow_mut().prune_notice = None;
                        }
                        refresh_check_lists(&st, &w);
                    }
                }
            });
        }

        let entry = Entry::new();
        entry.add_css_class("inline-edit");
        entry.set_text(&node.text);
        entry.set_hexpand(true);
        {
            let st = state.clone();
            let li = node.line_index;
            bind_inline_auto_save(state, FlushScope::Check, &entry, node.text.clone(), false, move |_, new_txt| {
                let td = st.borrow().config.resolved_trails_dir();
                if let Ok(mut pf) = PoliciesFile::load(&td) {
                    return pf.edit_node_by_line(li, new_txt) && pf.save().is_ok();
                }
                false
            });
        }

        let add_child_slot = GtkBox::new(Orientation::Horizontal, 6);
        add_child_slot.set_margin_start(((node.depth + 1) as i32) * 18);
        add_child_slot.set_visible(false);

        let add_child_btn = Button::with_label("+子");
        add_child_btn.add_css_class("pool-add-btn");
        add_child_btn.set_tooltip_text(Some("在此国策下新增子节点"));
        {
            let st = state.clone();
            let w = widgets.clone();
            let slot = add_child_slot.clone();
            let li = node.line_index;
            add_child_btn.connect_clicked(move |_| {
                flush_inline_edits(&st);
                slot.set_visible(true);
                let st_s = st.clone();
                let w_s = w.clone();
                let st_c = st.clone();
                let w_c = w.clone();
                enter_inline_edit(
                    &slot,
                    "",
                    move |new_text| {
                        let td = st_s.borrow().config.resolved_trails_dir();
                        if let Ok(mut pf) = PoliciesFile::load(&td) {
                            if pf.add_child_by_line(li, &new_text) && pf.save().is_ok() {
                                st_s.borrow_mut().prune_notice = None;
                                refresh_check_lists(&st_s, &w_s);
                            }
                        }
                    },
                    move || refresh_check_lists(&st_c, &w_c),
                );
            });
        }

        let del_btn = make_icon_button(
            "window-close-symbolic",
            18,
            "icon-danger-btn",
            "删除此国策节点及其子节点",
        );
        {
            let st = state.clone();
            let w = widgets.clone();
            let li = node.line_index;
            del_btn.connect_clicked(move |_| {
                flush_inline_edits(&st);
                let td = st.borrow().config.resolved_trails_dir();
                if let Ok(mut pf) = PoliciesFile::load(&td) {
                    let removed = pf.remove_subtree_by_line(li);
                    if removed > 0 && pf.save().is_ok() {
                        st.borrow_mut().prune_notice = if removed > 1 {
                            Some(format!("已删除该国策及 {} 个子节点", removed - 1))
                        } else {
                            None
                        };
                        refresh_check_lists(&st, &w);
                    }
                }
            });
        }

        row.append(&cb);
        row.append(&entry);
        row.append(&add_child_btn);
        row.append(&del_btn);
        node_box.append(&row);
        node_box.append(&add_child_slot);
    } else {
        let display_text = strip_simple_md_bold(&node.text);
        let cb = make_check_button(&display_text, node.checked);
        cb.set_hexpand(true);
        {
            let st = state.clone();
            let w = widgets.clone();
            let li = node.line_index;
            cb.connect_toggled(move |btn| {
                let checked = btn.is_active();
                let td = st.borrow().config.resolved_trails_dir();
                if let Ok(mut pf) = PoliciesFile::load(&td) {
                    let changed = pf.toggle_by_line(li, checked);
                    if pf.save().is_ok() {
                        if !checked && changed > 1 {
                            st.borrow_mut().prune_notice = Some(format!(
                                "已破条剪枝：级联取消 {} 个子节点",
                                changed - 1
                            ));
                        } else {
                            st.borrow_mut().prune_notice = None;
                        }
                        refresh_check_lists(&st, &w);
                    }
                }
            });
        }
        row.append(&cb);
        node_box.append(&row);
    }

    parent.append(&node_box);
}

fn refresh_record(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    state.borrow_mut().record_flushes.clear();
    let (trails_dir, day_start_hour, edit_mode) = {
        let s = state.borrow();
        (
            s.config.resolved_trails_dir(),
            s.config.day_start_hour(),
            s.edit_mode,
        )
    };
    let today = logical_today(day_start_hour);
    let routines = RoutinesFile::load(&trails_dir)
        .map(|r| r.items)
        .unwrap_or_default();
    let records = DailyFile::load_or_create(&trails_dir, today, &routines)
        .map(|d| d.records())
        .unwrap_or_default();

    let msg = state.borrow().record_notice.clone();
    if let Some(msg) = msg {
        widgets.record_notice_label.set_text(&msg);
    } else {
        widgets.record_notice_label.set_text("");
    }

    clear_box(&widgets.record_list);
    if records.is_empty() {
        let empty = Label::new(Some("今天还没有记录。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.record_list.append(&empty);
        return;
    }

    for (record_idx, entry) in records.into_iter().enumerate().rev() {
        let card = GtkBox::new(Orientation::Vertical, 6);
        card.add_css_class("record-card");

        if edit_mode {
            let hdr_row = GtkBox::new(Orientation::Horizontal, 6);
            let time_init = entry.time.clone().unwrap_or_default();
            let time_entry = Entry::new();
            time_entry.add_css_class("inline-time-edit");
            time_entry.set_width_chars(6);
            time_entry.set_max_width_chars(8);
            time_entry.set_placeholder_text(Some("HH:MM"));
            time_entry.set_text(&time_init);

            let sp = GtkBox::new(Orientation::Horizontal, 0);
            sp.set_hexpand(true);

            let del_btn = make_icon_button(
                "window-close-symbolic",
                18,
                "icon-danger-btn",
                "删除此条记录",
            );
            {
                let st = state.clone();
                let w = widgets.clone();
                del_btn.connect_clicked(move |_| {
                    flush_inline_edits(&st);
                    if with_today_daily(&st.borrow(), |d| {
                        d.remove_record_by_index(record_idx);
                        d.save()
                    })
                    .is_ok()
                    {
                        refresh_record(&st, &w);
                    }
                });
            }

            hdr_row.append(&time_entry);
            hdr_row.append(&sp);
            hdr_row.append(&del_btn);
            card.append(&hdr_row);

            let tv = TextView::new();
            tv.add_css_class("inline-record-edit");
            tv.set_wrap_mode(WrapMode::WordChar);
            tv.set_hexpand(true);
            tv.buffer().set_text(&entry.text);
            card.append(&tv);

            let last_saved = Rc::new(RefCell::new((time_init, entry.text.clone())));
            let st_s = state.clone();
            let te_c = time_entry.clone();
            let tv_c = tv.clone();
            let ls_c = last_saved.clone();
            let save_rec: Rc<dyn Fn()> = Rc::new(move || {
                let new_time = te_c.text().trim().to_string();
                let buf = tv_c.buffer();
                let new_body = buf
                    .text(&buf.start_iter(), &buf.end_iter(), false)
                    .trim()
                    .to_string();
                if new_body.is_empty() {
                    return;
                }
                let prev = ls_c.borrow().clone();
                if prev.0 == new_time && prev.1 == new_body {
                    return;
                }
                let t_opt = if new_time.is_empty() {
                    None
                } else {
                    Some(new_time.as_str())
                };
                if with_today_daily(&st_s.borrow(), |d| {
                    d.edit_record_by_index(record_idx, t_opt, &new_body);
                    d.save()
                })
                .is_ok()
                {
                    *ls_c.borrow_mut() = (new_time, new_body);
                }
            });

            {
                let f = save_rec.clone();
                time_entry.connect_activate(move |_| f());
            }
            let te_focus = EventControllerFocus::new();
            {
                let f = save_rec.clone();
                te_focus.connect_leave(move |_| f());
            }
            time_entry.add_controller(te_focus);

            let tv_focus = EventControllerFocus::new();
            {
                let f = save_rec.clone();
                tv_focus.connect_leave(move |_| f());
            }
            tv.add_controller(tv_focus);

            let tv_key = EventControllerKey::new();
            tv_key.set_propagation_phase(PropagationPhase::Capture);
            {
                let f = save_rec.clone();
                tv_key.connect_key_pressed(move |_, keyval, _, modifiers| {
                    let is_enter = keyval == gdk::Key::Return || keyval == gdk::Key::KP_Enter;
                    if is_enter && modifiers.contains(gdk::ModifierType::CONTROL_MASK) {
                        f();
                        return glib::Propagation::Stop;
                    }
                    glib::Propagation::Proceed
                });
            }
            tv.add_controller(tv_key);

            state.borrow_mut().record_flushes.push(save_rec);
        } else {
            if let Some(t) = entry.time {
                let tl = Label::new(Some(&t));
                tl.add_css_class("record-time");
                tl.set_halign(Align::Start);
                card.append(&tl);
            }
            let body = Label::new(Some(&entry.text));
            body.add_css_class("record-text");
            body.set_halign(Align::Start);
            body.set_xalign(0.0);
            body.set_wrap(true);
            body.set_selectable(true);
            card.append(&body);
        }

        widgets.record_list.append(&card);
    }
}

fn with_today_daily<F>(state: &SharedUi, f: F) -> Result<()>
where
    F: FnOnce(&mut DailyFile) -> Result<()>,
{
    let trails_dir = state.config.resolved_trails_dir();
    let routines = RoutinesFile::load(&trails_dir)
        .map(|r| r.items)
        .unwrap_or_default();
    let today = logical_today(state.config.day_start_hour());
    let mut daily = DailyFile::load_or_create(&trails_dir, today, &routines)?;
    f(&mut daily)
}

fn clear_box(container: &GtkBox) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn make_check_button(text: &str, checked: bool) -> CheckButton {
    let cb = CheckButton::new();
    let lbl = Label::new(Some(text));
    lbl.set_wrap(true);
    lbl.set_xalign(0.0);
    lbl.set_hexpand(true);
    cb.set_child(Some(&lbl));
    cb.set_active(checked);
    cb
}

fn strip_simple_md_bold(s: &str) -> String {
    s.replace("**", "")
}
