use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixListener;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::Result;
use chrono::{Local, Timelike};
use gtk4::gdk;
use gtk4::gio::ApplicationFlags;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, CssProvider,
    DrawingArea, DropDown, Entry, EventControllerKey, Label, Orientation, PropagationPhase,
    ScrolledWindow, Separator, Stack, StringList, TextView, WrapMode,
};

use crate::config::{AppPaths, Config, UiState};
use crate::ipc::{
    send_daemon_request_sync_timeout, try_send_ui_command, DaemonRequest, UiCommand,
};
use crate::logic::Tab;
use crate::screentime::{format_duration_compact, DaySummary, ScreentimeDb, TimelineSegment};
use crate::trails::{
    previous_day_incomplete_focus, DailyFile, EventsFile, PoliciesFile, RoutinesFile,
};

pub const EVERFOREST_CSS: &str = r#"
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
}

.root-box {
  background-color: @bg;
  padding: 14px 16px 14px 16px;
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
  padding: 6px 14px;
  font-size: 13px;
  font-weight: 600;
  box-shadow: none;
  min-height: 28px;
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
  font-size: 12px;
  font-weight: 600;
  padding-right: 6px;
}

.card {
  background-color: @bg_alt;
  border: 1px solid alpha(@border, 0.28);
  border-radius: 10px;
  padding: 12px 14px;
}

.section-header-btn {
  background: transparent;
  border: none;
  box-shadow: none;
  padding: 2px 2px;
  color: @fg;
}

.section-header-btn:hover {
  background-color: alpha(@bg2, 0.45);
  border-radius: 6px;
}

.section-title {
  color: @fg;
  font-size: 14px;
  font-weight: 700;
}

.section-badge {
  color: @muted;
  font-size: 12px;
  font-weight: 600;
}

.section-chevron {
  color: @aqua;
  font-size: 12px;
  font-weight: 700;
  min-width: 14px;
}

.subsection-title {
  color: @aqua;
  font-size: 12px;
  font-weight: 700;
  margin-top: 6px;
  margin-bottom: 2px;
}

.subsection-title.warn {
  color: @yellow;
}

.hero-time {
  color: @green;
  font-size: 22px;
  font-weight: 700;
}

.muted-label {
  color: @muted;
  font-size: 12px;
}

.empty-hint {
  color: @muted;
  font-size: 12px;
  padding: 6px 2px;
}

.freeze-banner {
  background-color: @bg2;
  border: 1px solid alpha(@border, 0.35);
  border-radius: 7px;
  padding: 6px 10px;
  color: @muted;
  font-size: 12px;
}

.freeze-banner.active {
  border-color: alpha(@yellow, 0.75);
  color: @yellow;
}

.prune-hint {
  color: @yellow;
  font-size: 12px;
}

.item-row {
  padding: 3px 2px;
  border-radius: 6px;
}

.item-row:hover {
  background-color: alpha(@bg2, 0.42);
}

.item-done label {
  color: @muted;
}

.policy-row {
  padding: 2px 2px;
  border-radius: 5px;
}

.policy-row:hover {
  background-color: alpha(@bg2, 0.38);
}

.policy-section-title {
  color: @blue;
  font-size: 12px;
  font-weight: 700;
  margin-top: 6px;
  margin-bottom: 2px;
}

checkbutton {
  color: @fg;
  font-size: 13px;
}

checkbutton check {
  background-color: @bg_deep;
  border: 1px solid alpha(@border, 0.7);
  border-radius: 4px;
  min-width: 15px;
  min-height: 15px;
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
  font-size: 13px;
}

entry {
  padding: 5px 10px;
  min-height: 30px;
}

entry:focus-within, textview:focus-within {
  border-color: @green;
}

textview {
  padding: 8px 10px;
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
  padding: 4px 8px;
  box-shadow: none;
  font-size: 12px;
}

button.action-btn {
  background-color: @bg2;
  color: @fg;
  border: 1px solid alpha(@border, 0.45);
  border-radius: 7px;
  padding: 4px 10px;
  font-size: 12px;
  font-weight: 600;
  box-shadow: none;
  min-height: 26px;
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
  padding: 7px 18px;
  font-size: 13px;
  font-weight: 700;
  box-shadow: none;
  min-height: 32px;
}

button.primary-btn:hover {
  background-color: @aqua;
}

button.icon-danger-btn {
  background: transparent;
  color: @muted;
  border: none;
  border-radius: 5px;
  padding: 2px 6px;
  font-size: 13px;
  box-shadow: none;
  min-width: 24px;
  min-height: 24px;
}

button.icon-danger-btn:hover {
  color: @red;
  background-color: alpha(@red, 0.14);
}

button.pool-add-btn {
  background-color: alpha(@aqua, 0.16);
  color: @aqua;
  border: 1px solid alpha(@aqua, 0.4);
  border-radius: 6px;
  padding: 2px 8px;
  font-size: 11px;
  font-weight: 700;
  box-shadow: none;
  min-height: 22px;
}

button.pool-add-btn:hover {
  background-color: @aqua;
  color: @bg;
}

.legend-row {
  padding: 2px 2px;
}

.legend-name {
  color: @fg;
  font-size: 12px;
  font-weight: 600;
}

.legend-dur {
  color: @muted;
  font-size: 12px;
}

.record-card {
  background-color: @bg2;
  border: 1px solid alpha(@border, 0.22);
  border-radius: 8px;
  padding: 8px 10px;
}

.record-time {
  color: @blue;
  font-size: 11px;
  font-weight: 700;
}

.record-text {
  color: @fg;
  font-size: 13px;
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
    summary: DaySummary,
    bucket_colors: HashMap<String, (f64, f64, f64)>,
    prune_notice: Option<String>,
    record_notice: Option<String>,
    st_db: Option<ScreentimeDb>,
}

struct UiWidgets {
    window: ApplicationWindow,
    stack: Stack,
    tab_plan_btn: Button,
    tab_check_btn: Button,
    tab_record_btn: Button,
    header_meta: Label,

    // Plan tab
    plan_focus_list: GtkBox,
    plan_pool_list: GtkBox,
    plan_section_dropdown: DropDown,
    plan_section_names: Rc<RefCell<Vec<String>>>,

    // Check tab
    st_chevron: Label,
    st_badge: Label,
    st_body: GtkBox,
    st_total_label: Label,
    st_timeline: DrawingArea,
    st_legend_list: GtkBox,

    tasks_chevron: Label,
    tasks_badge: Label,
    tasks_body: GtkBox,
    tasks_list: GtkBox,

    routines_chevron: Label,
    routines_badge: Label,
    routines_body: GtkBox,
    routines_list: GtkBox,

    policies_chevron: Label,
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

pub fn run_ui(paths: AppPaths, config: Config, initial_tab: Tab) -> Result<()> {
    paths.ensure_dirs()?;

    // 单实例：若已有窗口在监听，直接切换 Tab 并聚焦后退出
    if try_send_ui_command(&paths.ui_sock, &UiCommand::Open { tab: initial_tab }) {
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
    let state = Rc::new(RefCell::new(SharedUi {
        ui_state: paths.load_ui_state(),
        paths,
        config,
        active_tab: initial_tab,
        summary: DaySummary::default(),
        bucket_colors: HashMap::new(),
        prune_notice: None,
        record_notice: None,
        st_db,
    }));

    app.connect_activate(move |app| {
        load_css();
        let widgets = build_window(app, state.clone());
        apply_tab(&state, &widgets, state.borrow().active_tab);
        refresh_all(&state, &widgets);
        widgets.window.present();

        // 监听单实例 IPC 命令
        if let Some(rx) = cmd_rx.borrow_mut().take() {
            let st_c = state.clone();
            let w_c = widgets.clone();
            glib::timeout_add_local(Duration::from_millis(120), move || {
                while let Ok(cmd) = rx.try_recv() {
                    match cmd {
                        UiCommand::Open { tab } => {
                            apply_tab(&st_c, &w_c, tab);
                            refresh_all(&st_c, &w_c);
                            w_c.window.present();
                        }
                        UiCommand::Close => {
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
            stack: self.stack.clone(),
            tab_plan_btn: self.tab_plan_btn.clone(),
            tab_check_btn: self.tab_check_btn.clone(),
            tab_record_btn: self.tab_record_btn.clone(),
            header_meta: self.header_meta.clone(),
            plan_focus_list: self.plan_focus_list.clone(),
            plan_pool_list: self.plan_pool_list.clone(),
            plan_section_dropdown: self.plan_section_dropdown.clone(),
            plan_section_names: self.plan_section_names.clone(),
            st_chevron: self.st_chevron.clone(),
            st_badge: self.st_badge.clone(),
            st_body: self.st_body.clone(),
            st_total_label: self.st_total_label.clone(),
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

    let root = GtkBox::new(Orientation::Vertical, 12);
    root.add_css_class("root-box");
    window.set_child(Some(&root));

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

    tab_bar.append(&tab_plan_btn);
    tab_bar.append(&tab_check_btn);
    tab_bar.append(&tab_record_btn);
    tab_bar.append(&spacer);
    tab_bar.append(&header_meta);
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
        stack,
        tab_plan_btn: tab_plan_btn.clone(),
        tab_check_btn: tab_check_btn.clone(),
        tab_record_btn: tab_record_btn.clone(),
        header_meta,
        plan_focus_list,
        plan_pool_list,
        plan_section_dropdown,
        plan_section_names,
        st_chevron,
        st_badge,
        st_body,
        st_total_label,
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
            apply_tab(&st, &w, Tab::Plan);
            refresh_all(&st, &w);
        });
    }
    {
        let st = state.clone();
        let w = widgets.clone();
        tab_check_btn.connect_clicked(move |_| {
            apply_tab(&st, &w, Tab::Check);
            refresh_all(&st, &w);
        });
    }
    {
        let st = state.clone();
        let w = widgets.clone();
        tab_record_btn.connect_clicked(move |_| {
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
                w.window.close();
                return glib::Propagation::Stop;
            }
            if modifiers.contains(gdk::ModifierType::ALT_MASK) {
                match keyval {
                    gdk::Key::_1 => {
                        apply_tab(&st, &w, Tab::Plan);
                        refresh_all(&st, &w);
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_2 => {
                        apply_tab(&st, &w, Tab::Check);
                        refresh_all(&st, &w);
                        return glib::Propagation::Stop;
                    }
                    gdk::Key::_3 => {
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
            let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
            {
                let mut s = st.borrow_mut();
                let trails_dir = s.config.resolved_trails_dir();
                let routines = RoutinesFile::load(&trails_dir)
                    .map(|r| r.items)
                    .unwrap_or_default();
                let _ = DailyFile::load_or_create(
                    &trails_dir,
                    Local::now().date_naive(),
                    &routines,
                );
                s.ui_state.planned_date = Some(today);
                let _ = s.paths.save_ui_state(&s.ui_state);
            }
            apply_tab(&st, &w, Tab::Check);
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
    let scroll = ScrolledWindow::new();
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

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
    Label,
    Label,
    GtkBox,
    Label,
    DrawingArea,
    GtkBox,
    Button,
    Label,
    Label,
    GtkBox,
    GtkBox,
    Button,
    Label,
    Label,
    GtkBox,
    GtkBox,
    Button,
    Label,
    Label,
    GtkBox,
    Label,
    Label,
    GtkBox,
) {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

    let outer = GtkBox::new(Orientation::Vertical, 10);
    outer.set_margin_bottom(6);
    scroll.set_child(Some(&outer));

    // Card 1: 屏幕使用时间 (00:00 -> 24:00 全天时间轴)
    let (st_card, st_header_btn, st_chevron, st_badge, st_body) =
        make_collapsible_card("屏幕使用时间");
    let st_total_row = GtkBox::new(Orientation::Horizontal, 8);
    let st_total_label = Label::new(Some("0m"));
    st_total_label.add_css_class("hero-time");
    let st_total_hint = Label::new(Some("今日活跃时长 · 00:00 → 24:00"));
    st_total_hint.add_css_class("muted-label");
    st_total_hint.set_valign(Align::End);
    st_total_hint.set_margin_bottom(4);
    st_total_row.append(&st_total_label);
    st_total_row.append(&st_total_hint);
    st_body.append(&st_total_row);

    let st_timeline = DrawingArea::new();
    st_timeline.set_hexpand(true);
    st_timeline.set_content_height(64);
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
            if !(4.0..=42.0).contains(&(y as f64)) {
                return false;
            }
            let s = st_tip.borrow();
            let text = timeline_tooltip_text(x as f64, width, &s.summary);
            tooltip.set_text(Some(&text));
            true
        });
    }
    st_body.append(&st_timeline);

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

fn make_collapsible_card(title: &str) -> (GtkBox, Button, Label, Label, GtkBox) {
    let card = GtkBox::new(Orientation::Vertical, 8);
    card.add_css_class("card");

    let header_btn = Button::new();
    header_btn.add_css_class("section-header-btn");

    let header_row = GtkBox::new(Orientation::Horizontal, 8);
    let chevron = Label::new(Some("▾"));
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

fn build_record_page() -> (ScrolledWindow, TextView, Button, Label, GtkBox) {
    let scroll = ScrolledWindow::new();
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);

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
        chev.set_text(if open { "▾" } else { "▸" });
        body.set_visible(open);
    }
}

fn refresh_all(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    apply_fold_states(state, widgets);
    refresh_screentime(state, widgets);
    refresh_plan(state, widgets);
    refresh_check_lists(state, widgets);
    refresh_record(state, widgets);
    update_header_meta(state, widgets);
}

fn update_header_meta(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let s = state.borrow();
    let date_str = Local::now().format("%m-%d").to_string();
    let dur = format_duration_compact(s.summary.total_seconds);
    widgets.header_meta.set_text(&format!("{date_str} · {dur}"));
}

fn refresh_screentime(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let today = Local::now().date_naive();
    let live = {
        let sock = state.borrow().paths.daemon_sock.clone();
        send_daemon_request_sync_timeout(&sock, &DaemonRequest::Status, Duration::from_millis(250))
            .ok()
            .and_then(|r| r.live_session)
    };
    let summary = {
        let mut s = state.borrow_mut();
        if s.st_db.is_none() {
            s.st_db = ScreentimeDb::open_readonly(&s.paths.screentime_db)
                .ok()
                .flatten();
        }
        s.st_db
            .as_ref()
            .and_then(|db| db.query_day(today, live.as_ref()).ok())
            .unwrap_or_else(|| DaySummary {
                date: today.format("%Y-%m-%d").to_string(),
                total_seconds: 0,
                buckets: Vec::new(),
                segments: Vec::new(),
            })
    };

    let mut colors = HashMap::new();
    for (idx, b) in summary.buckets.iter().enumerate() {
        colors.insert(b.bucket.clone(), rgb_for_index(idx));
    }

    let total_str = format_duration_compact(summary.total_seconds);
    widgets.st_total_label.set_text(&total_str);
    widgets.st_badge.set_text(&total_str);

    {
        let mut s = state.borrow_mut();
        s.summary = summary.clone();
        s.bucket_colors = colors.clone();
    }

    widgets.st_timeline.queue_draw();

    // 重建颜色图例 + 今日汇总时长
    clear_box(&widgets.st_legend_list);
    if summary.buckets.is_empty() {
        let empty = Label::new(Some("今天暂无活跃窗口记录（后台 `reminder daemon` 启动后自动采集）"));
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
        swatch.set_content_width(10);
        swatch.set_content_height(10);
        swatch.set_valign(Align::Center);
        swatch.set_draw_func(move |_, cr, w, h| {
            rounded_rect(cr, 0.0, 0.0, w as f64, h as f64, 3.0);
            cr.set_source_rgb(rgb.0, rgb.1, rgb.2);
            let _ = cr.fill();
        });

        let name = Label::new(Some(&b.bucket));
        name.add_css_class("legend-name");
        name.set_width_chars(14);
        name.set_max_width_chars(18);
        name.set_xalign(0.0);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);

        let bar = DrawingArea::new();
        bar.set_hexpand(true);
        bar.set_content_height(8);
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
    let bar_h = 28.0;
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

    // 3. 当前时刻细标线
    let now = Local::now();
    let now_sec = (now.hour() * 3600 + now.minute() * 60 + now.second()) as f64;
    let now_x = (bar_x + (now_sec / 86_400.0) * bar_w).clamp(bar_x + 1.0, bar_x + bar_w - 1.0);
    cr.set_source_rgba(0.827, 0.776, 0.667, 0.92); // #d3c6aa
    cr.set_line_width(1.5);
    cr.move_to(now_x, bar_y - 4.0);
    cr.line_to(now_x, bar_y + bar_h + 3.0);
    let _ = cr.stroke();
    cr.arc(now_x, bar_y - 5.0, 2.5, 0.0, std::f64::consts::TAU);
    cr.set_source_rgb(0.655, 0.753, 0.502); // #a7c080
    let _ = cr.fill();

    // 4. 底部刻度线与小时标签 (00, 06, 12, 18, 24)
    for hour in [3, 9, 15, 21] {
        let x = bar_x + (hour as f64 / 24.0) * bar_w;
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
    cr.set_font_size(10.5);
    for hour in [0, 6, 12, 18, 24] {
        let x = bar_x + (hour as f64 / 24.0) * bar_w;
        cr.set_source_rgba(0.522, 0.573, 0.537, 0.85); // #859289
        cr.set_line_width(1.0);
        cr.move_to(x, bar_y + bar_h + 1.0);
        cr.line_to(x, bar_y + bar_h + 6.0);
        let _ = cr.stroke();

        let label = format!("{hour:02}");
        if let Ok(ext) = cr.text_extents(&label) {
            let tx = match hour {
                0 => x + 1.0,
                24 => x - ext.width() - 1.0,
                _ => x - ext.width() / 2.0,
            };
            cr.move_to(tx, bar_y + bar_h + 18.0);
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

fn timeline_tooltip_text(x: f64, width: f64, summary: &DaySummary) -> String {
    let sec = ((x / width) * 86_400.0).clamp(0.0, 86_400.0);
    let tol_sec = (3.0 / width) * 86_400.0;
    if let Some(seg) = find_segment_at(sec, tol_sec, &summary.segments) {
        let start = format_sec_hhmm(seg.start_sec_of_day);
        let end = format_sec_hhmm(seg.end_sec_of_day);
        let dur = format_duration_compact((seg.end_ts - seg.start_ts).max(1));
        let title_trimmed = truncate_chars(&seg.title, 64);
        if title_trimmed.is_empty() {
            format!("{start} – {end} ({dur}) · {}", seg.bucket)
        } else {
            format!("{start} – {end} ({dur}) · {}\n{title_trimmed}", seg.bucket)
        }
    } else {
        format!("{} · 空闲 / 锁屏", format_sec_hhmm(sec))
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

fn format_sec_hhmm(sec: f64) -> String {
    let total_mins = (sec.clamp(0.0, 86_400.0) / 60.0).round() as u32;
    let h = (total_mins / 60).min(24);
    let m = if h == 24 { 0 } else { total_mins % 60 };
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
    let trails_dir = state.borrow().config.resolved_trails_dir();
    let today = Local::now().date_naive();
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

            let del_btn = Button::with_label("×");
            del_btn.add_css_class("icon-danger-btn");
            del_btn.set_tooltip_text(Some("从今日聚焦移除"));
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
            append_pool_row(&widgets.plan_pool_list, &item.text, state.clone(), widgets.clone());
        }
    }

    if let Some(ev) = events {
        let mut last_section = String::new();
        for item in ev.incomplete_items() {
            rendered_any = true;
            if item.section != last_section {
                last_section = item.section.clone();
                let hdr = Label::new(Some(&last_section));
                hdr.add_css_class("subsection-title");
                hdr.set_halign(Align::Start);
                widgets.plan_pool_list.append(&hdr);
            }
            append_pool_row(&widgets.plan_pool_list, &item.text, state.clone(), widgets.clone());
        }
    }

    if !rendered_any {
        let empty = Label::new(Some("事件池暂无未完成条目。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.plan_pool_list.append(&empty);
    }
}

fn append_pool_row(
    parent: &GtkBox,
    text: &str,
    state: Rc<RefCell<SharedUi>>,
    widgets: UiWidgets,
) {
    let row = GtkBox::new(Orientation::Horizontal, 8);
    row.add_css_class("item-row");
    let lbl = Label::new(Some(text));
    lbl.set_hexpand(true);
    lbl.set_xalign(0.0);
    lbl.set_wrap(true);
    let add_btn = Button::with_label("+ 加入");
    add_btn.add_css_class("pool-add-btn");
    let txt = text.to_string();
    add_btn.connect_clicked(move |_| {
        if with_today_daily(&state.borrow(), |d| {
            let exists = d.focus_items().iter().any(|it| it.text.trim() == txt.trim());
            if !exists {
                d.add_focus(&txt);
                return d.save();
            }
            Ok(())
        })
        .is_ok()
        {
            refresh_all(&state, &widgets);
        }
    });
    row.append(&lbl);
    row.append(&add_btn);
    parent.append(&row);
}

fn refresh_check_lists(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let trails_dir = state.borrow().config.resolved_trails_dir();
    let today = Local::now().date_naive();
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
        let empty = Label::new(Some("今天还没选聚焦任务，去「计划」页挑几条。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.tasks_list.append(&empty);
    } else {
        for item in focus {
            let cb = make_check_button(&item.text, item.checked);
            if item.checked {
                cb.add_css_class("item-done");
            }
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
            widgets.tasks_list.append(&cb);
        }
    }

    // 每日日常
    clear_box(&widgets.routines_list);
    let r_items = daily.as_ref().map(DailyFile::routine_items).unwrap_or_default();
    let done_r = r_items.iter().filter(|t| t.checked).count();
    widgets
        .routines_badge
        .set_text(&format!("{done_r}/{}", r_items.len()));
    if r_items.is_empty() {
        let empty = Label::new(Some("暂无日常项（可在 routines.md 中维护）。"));
        empty.add_css_class("empty-hint");
        empty.set_halign(Align::Start);
        widgets.routines_list.append(&empty);
    } else {
        for item in r_items {
            let cb = make_check_button(&item.text, item.checked);
            if item.checked {
                cb.add_css_class("item-done");
            }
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
            widgets.routines_list.append(&cb);
        }
    }

    // RSIP 国策树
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
            if freeze != "无" && !freeze.is_empty() {
                widgets.policies_freeze_label.add_css_class("active");
            } else {
                widgets.policies_freeze_label.remove_css_class("active");
            }

            if let Some(notice) = state.borrow().prune_notice.clone() {
                widgets.policies_prune_label.set_text(&notice);
                widgets.policies_prune_label.set_visible(true);
            } else {
                widgets.policies_prune_label.set_visible(false);
            }

            let mut last_section = String::new();
            for node in &policies.nodes {
                if node.section != last_section {
                    last_section = node.section.clone();
                    let sec_lbl = Label::new(Some(&last_section));
                    sec_lbl.add_css_class("policy-section-title");
                    sec_lbl.set_halign(Align::Start);
                    widgets.policies_list.append(&sec_lbl);
                }

                let row = GtkBox::new(Orientation::Horizontal, 4);
                row.add_css_class("policy-row");
                row.set_margin_start((node.depth as i32) * 18);

                let display_text = strip_simple_md_bold(&node.text);
                let cb_text = if node.depth > 0 {
                    format!("└ {display_text}")
                } else {
                    display_text
                };
                let cb = make_check_button(&cb_text, node.checked);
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
                row.append(&cb);
                widgets.policies_list.append(&row);
            }
        }
        Err(err) => {
            let lbl = Label::new(Some(&format!("读取 policies.md 失败: {err}")));
            lbl.add_css_class("empty-hint");
            widgets.policies_list.append(&lbl);
        }
    }
}

fn refresh_record(state: &Rc<RefCell<SharedUi>>, widgets: &UiWidgets) {
    let trails_dir = state.borrow().config.resolved_trails_dir();
    let today = Local::now().date_naive();
    let routines = RoutinesFile::load(&trails_dir)
        .map(|r| r.items)
        .unwrap_or_default();
    let records = DailyFile::load_or_create(&trails_dir, today, &routines)
        .map(|d| d.records())
        .unwrap_or_default();

    if let Some(msg) = state.borrow().record_notice.clone() {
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

    for entry in records.into_iter().rev() {
        let card = GtkBox::new(Orientation::Vertical, 4);
        card.add_css_class("record-card");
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
    let mut daily = DailyFile::load_or_create(&trails_dir, Local::now().date_naive(), &routines)?;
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
