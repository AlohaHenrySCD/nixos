use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_trails_dir")]
    pub trails_dir: String,
    #[serde(default = "default_day_start_hour")]
    pub day_start_hour: u32,
    #[serde(default = "default_hourly_reminder_minutes")]
    pub hourly_reminder_minutes: u64,
    #[serde(default = "default_unlock_cooldown_seconds")]
    pub unlock_cooldown_seconds: u64,
    #[serde(default = "default_app_aliases")]
    pub app_aliases: BTreeMap<String, String>,
    #[serde(default = "default_title_rules")]
    pub title_rules: Vec<TitleRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TitleRule {
    /// 可选：仅当 app_id 匹配列表中任意一项（大小写不敏感）时生效；留空则匹配所有应用。
    #[serde(default)]
    pub app_ids: Vec<String>,
    /// 大小写不敏感子串匹配窗口标题（与 regex 二选一，同时设置时优先 regex）。
    #[serde(default)]
    pub contains: Option<String>,
    /// 正则匹配窗口标题。
    #[serde(default)]
    pub regex: Option<String>,
    /// 归类后的可读名称。
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct CompiledTitleRule {
    pub app_ids_lower: Vec<String>,
    pub contains_lower: Option<String>,
    pub regex: Option<Regex>,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_path: PathBuf,
    pub state_dir: PathBuf,
    pub archive_dir: PathBuf,
    pub screentime_db: PathBuf,
    pub ui_state_path: PathBuf,
    pub daemon_sock: PathBuf,
    pub ui_sock: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiState {
    #[serde(default = "default_sections")]
    pub sections: CheckSections,
    #[serde(default)]
    pub planned_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckSections {
    #[serde(default = "default_true")]
    pub screentime: bool,
    #[serde(default = "default_true")]
    pub today_tasks: bool,
    #[serde(default = "default_true")]
    pub routines: bool,
    #[serde(default = "default_true")]
    pub policies: bool,
}

fn default_true() -> bool {
    true
}

fn default_trails_dir() -> String {
    "~/Documents/obsidian/trails".to_string()
}

fn default_day_start_hour() -> u32 {
    6
}

fn default_hourly_reminder_minutes() -> u64 {
    60
}

fn default_unlock_cooldown_seconds() -> u64 {
    30
}

fn default_sections() -> CheckSections {
    CheckSections {
        screentime: true,
        today_tasks: true,
        routines: true,
        policies: true,
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            sections: default_sections(),
            planned_date: None,
        }
    }
}

fn default_app_aliases() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("kitty".to_string(), "Terminal".to_string());
    map.insert("google-chrome".to_string(), "Chrome".to_string());
    map.insert("chromium-browser".to_string(), "Chromium".to_string());
    map.insert("chromium".to_string(), "Chromium".to_string());
    map.insert("firefox".to_string(), "Firefox".to_string());
    map.insert("md.obsidian.Obsidian".to_string(), "Obsidian".to_string());
    map.insert("com.t3tools.T3Code".to_string(), "T3 Code".to_string());
    map.insert("wechat".to_string(), "WeChat".to_string());
    map
}

fn browser_app_ids() -> Vec<String> {
    vec![
        "chromium-browser".to_string(),
        "chromium".to_string(),
        "google-chrome".to_string(),
        "firefox".to_string(),
        "zen".to_string(),
        "org.mozilla.firefox".to_string(),
    ]
}

fn default_title_rules() -> Vec<TitleRule> {
    vec![
        TitleRule {
            app_ids: browser_app_ids(),
            contains: Some("bilibili".to_string()),
            regex: None,
            label: "Bilibili".to_string(),
        },
        TitleRule {
            app_ids: browser_app_ids(),
            contains: Some("哔哩哔哩".to_string()),
            regex: None,
            label: "Bilibili".to_string(),
        },
        TitleRule {
            app_ids: browser_app_ids(),
            contains: Some("youtube".to_string()),
            regex: None,
            label: "YouTube".to_string(),
        },
        TitleRule {
            app_ids: browser_app_ids(),
            contains: Some("知乎".to_string()),
            regex: None,
            label: "知乎".to_string(),
        },
        TitleRule {
            app_ids: browser_app_ids(),
            contains: Some("zhihu".to_string()),
            regex: None,
            label: "知乎".to_string(),
        },
        TitleRule {
            app_ids: browser_app_ids(),
            contains: None,
            regex: Some(r"(?i)(/ ?x\s*[-—|]|on x:|[-—|]\s*x\s*[-—|]|twitter)".to_string()),
            label: "X".to_string(),
        },
        TitleRule {
            app_ids: browser_app_ids(),
            contains: Some("github".to_string()),
            regex: None,
            label: "GitHub".to_string(),
        },
    ]
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trails_dir: default_trails_dir(),
            day_start_hour: default_day_start_hour(),
            hourly_reminder_minutes: default_hourly_reminder_minutes(),
            unlock_cooldown_seconds: default_unlock_cooldown_seconds(),
            app_aliases: default_app_aliases(),
            title_rules: default_title_rules(),
        }
    }
}

pub fn default_config_toml() -> &'static str {
    r#"# reminder 配置文件
# 首次运行自动生成，修改后重启 `reminder daemon` 生效。

# Obsidian trails 目录路径
trails_dir = "~/Documents/obsidian/trails"

# 一天的起始小时（0-23，默认 6 表示 06:00 到次日 06:00 算作同一天）
day_start_hour = 6

# 连续未锁屏使用多少分钟后发送桌面提醒
hourly_reminder_minutes = 60

# 解锁触发弹窗的冷却秒数，避免短时间频繁解锁重复弹出
unlock_cooldown_seconds = 30

# app_id 到可读显示名的映射
[app_aliases]
kitty = "Terminal"
google-chrome = "Chrome"
chromium-browser = "Chromium"
chromium = "Chromium"
firefox = "Firefox"
"md.obsidian.Obsidian" = "Obsidian"
"com.t3tools.T3Code" = "T3 Code"
wechat = "WeChat"

# 按窗口标题细分的归类规则（从上到下首条匹配生效）
# 支持 contains（大小写不敏感子串）或 regex（正则）；app_ids 留空匹配所有应用。
[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
contains = "bilibili"
label = "Bilibili"

[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
contains = "哔哩哔哩"
label = "Bilibili"

[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
contains = "youtube"
label = "YouTube"

[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
contains = "知乎"
label = "知乎"

[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
contains = "zhihu"
label = "知乎"

[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
regex = '(?i)(/ ?x\s*[-—|]|on x:|[-—|]\s*x\s*[-—|]|twitter)'
label = "X"

[[title_rules]]
app_ids = ["chromium-browser", "chromium", "google-chrome", "firefox", "zen", "org.mozilla.firefox"]
contains = "github"
label = "GitHub"
"#
}

impl Config {
    pub fn resolved_trails_dir(&self) -> PathBuf {
        expand_tilde(&self.trails_dir)
    }

    pub fn day_start_hour(&self) -> u32 {
        self.day_start_hour % 24
    }

    pub fn compile_title_rules(&self) -> Vec<CompiledTitleRule> {
        self.title_rules
            .iter()
            .filter_map(|rule| {
                let regex = match &rule.regex {
                    Some(pat) if !pat.trim().is_empty() => match Regex::new(pat) {
                        Ok(re) => Some(re),
                        Err(err) => {
                            tracing::warn!(pattern = %pat, error = %err, "忽略无效 title_rules 正则");
                            return None;
                        }
                    },
                    _ => None,
                };
                let contains_lower = rule
                    .contains
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_lowercase);
                if regex.is_none() && contains_lower.is_none() {
                    return None;
                }
                Some(CompiledTitleRule {
                    app_ids_lower: rule.app_ids.iter().map(|s| s.to_lowercase()).collect(),
                    contains_lower,
                    regex,
                    label: rule.label.clone(),
                })
            })
            .collect()
    }

    pub fn classify_bucket(
        &self,
        compiled_rules: &[CompiledTitleRule],
        app_id: &str,
        title: &str,
    ) -> String {
        let app_lower = app_id.to_lowercase();
        let title_lower = title.to_lowercase();

        for rule in compiled_rules {
            if !rule.app_ids_lower.is_empty() && !rule.app_ids_lower.contains(&app_lower) {
                continue;
            }
            if let Some(re) = &rule.regex {
                if re.is_match(title) {
                    return rule.label.clone();
                }
            } else if let Some(sub) = &rule.contains_lower {
                if title_lower.contains(sub) {
                    return rule.label.clone();
                }
            }
        }

        if let Some(alias) = self.app_aliases.get(app_id) {
            return alias.clone();
        }
        if let Some((_, alias)) = self
            .app_aliases
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(app_id))
        {
            return alias.clone();
        }

        let trimmed = app_id.trim();
        if trimmed.is_empty() {
            "未知应用".to_string()
        } else {
            trimmed.to_string()
        }
    }
}

impl AppPaths {
    pub fn resolve() -> Result<Self> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .context("无法读取 HOME 环境变量")?;

        let config_base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".config"));
        let state_base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| home.join(".local/state"));
        let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute());

        let state_dir = state_base.join("reminder");
        let sock_dir = runtime_dir
            .map(|r| r.join("reminder"))
            .unwrap_or_else(|| state_dir.clone());

        Ok(Self {
            config_path: config_base.join("reminder/config.toml"),
            archive_dir: state_dir.join("archive"),
            screentime_db: state_dir.join("screentime.db"),
            ui_state_path: state_dir.join("ui_state.json"),
            daemon_sock: sock_dir.join("daemon.sock"),
            ui_sock: sock_dir.join("ui.sock"),
            state_dir,
        })
    }

    pub fn ensure_dirs(&self) -> Result<()> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("创建配置目录失败: {}", parent.display()))?;
        }
        fs::create_dir_all(&self.state_dir)
            .with_context(|| format!("创建状态目录失败: {}", self.state_dir.display()))?;
        fs::create_dir_all(&self.archive_dir)
            .with_context(|| format!("创建归档目录失败: {}", self.archive_dir.display()))?;
        if let Some(parent) = self.daemon_sock.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("创建 socket 目录失败: {}", parent.display()))?;
        }
        Ok(())
    }

    pub fn load_or_create_config(&self) -> Result<Config> {
        self.ensure_dirs()?;
        if !self.config_path.exists() {
            fs::write(&self.config_path, default_config_toml()).with_context(|| {
                format!("写入默认配置失败: {}", self.config_path.display())
            })?;
        }
        let raw = fs::read_to_string(&self.config_path)
            .with_context(|| format!("读取配置失败: {}", self.config_path.display()))?;
        let cfg: Config = toml::from_str(&raw)
            .with_context(|| format!("解析配置 TOML 失败: {}", self.config_path.display()))?;
        Ok(cfg)
    }

    pub fn load_ui_state(&self) -> UiState {
        let Ok(raw) = fs::read_to_string(&self.ui_state_path) else {
            return UiState::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_ui_state(&self, state: &UiState) -> Result<()> {
        self.ensure_dirs()?;
        let data = serde_json::to_string_pretty(state).context("序列化 ui_state.json 失败")?;
        write_atomic(&self.ui_state_path, &data)
    }
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if path == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    } else if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
}

pub fn write_atomic(path: &Path, content: &str) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .with_context(|| format!("创建父目录失败: {}", parent.display()))?;
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp_path, content)
        .with_context(|| format!("写入临时文件失败: {}", tmp_path.display()))?;
    fs::rename(&tmp_path, path)
        .with_context(|| format!("原子替换文件失败: {}", path.display()))?;
    Ok(())
}
