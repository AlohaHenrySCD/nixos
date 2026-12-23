use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::NaiveDate;

use crate::config::write_atomic;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskLine {
    pub line_index: usize,
    pub section: String,
    pub indent: usize,
    pub checked: bool,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct EventsFile {
    path: PathBuf,
    lines: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct RoutinesFile {
    pub items: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyNode {
    pub line_index: usize,
    pub section: String,
    pub indent_cols: usize,
    pub depth: usize,
    pub parent_index: Option<usize>,
    pub checked: bool,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct PoliciesFile {
    path: PathBuf,
    lines: Vec<String>,
    pub freeze_status: String,
    pub nodes: Vec<PolicyNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordEntry {
    pub time: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct DailyFile {
    pub path: PathBuf,
    lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviousFocusItem {
    pub date: NaiveDate,
    pub text: String,
}

fn parse_heading(line: &str) -> Option<(usize, &str)> {
    let trimmed = line.trim_end();
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=6).contains(&hashes) {
        let rest = trimmed[hashes..].strip_prefix(' ')?;
        return Some((hashes, rest.trim()));
    }
    None
}

/// 解析 `- [ ] text`、`* [x] text`、`1. [ ] text` 等 Markdown 待办行。
/// 返回 (前导缩进列数, 前缀含空格直到 `[`, 是否勾选, 内容文本)。
fn parse_task_line(line: &str) -> Option<(usize, String, bool, String)> {
    let mut indent_cols = 0usize;
    let mut byte_idx = 0usize;
    for ch in line.chars() {
        match ch {
            ' ' => {
                indent_cols += 1;
                byte_idx += 1;
            }
            '\t' => {
                indent_cols += 2;
                byte_idx += 1;
            }
            _ => break,
        }
    }
    let rest = &line[byte_idx..];

    let marker_len = if rest.starts_with("- ") || rest.starts_with("* ") {
        2
    } else {
        let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 && rest[digits..].starts_with(". ") {
            digits + 2
        } else {
            return None;
        }
    };

    let after_marker = &rest[marker_len..];
    let (checked, text_part) = if let Some(t) = after_marker.strip_prefix("[ ]") {
        (false, t)
    } else if let Some(t) = after_marker.strip_prefix("[x]") {
        (true, t)
    } else {
        let t = after_marker.strip_prefix("[X]")?;
        (true, t)
    };

    let text = text_part.strip_prefix(' ').unwrap_or(text_part).trim_end();
    let prefix = line[..byte_idx + marker_len].to_string();
    Some((indent_cols, prefix, checked, text.to_string()))
}

fn replace_checkbox_state(line: &str, checked: bool) -> String {
    let Some((_, prefix, _, _)) = parse_task_line(line) else {
        return line.to_string();
    };
    let rest = &line[prefix.len()..];
    let mark = if checked { "[x]" } else { "[ ]" };
    if rest.len() >= 3 {
        format!("{prefix}{mark}{}", &rest[3..])
    } else {
        format!("{prefix}{mark}")
    }
}

fn split_lines_preserve(raw: &str) -> Vec<String> {
    if raw.is_empty() {
        return Vec::new();
    }
    raw.lines().map(|s| s.to_string()).collect()
}

fn join_lines_trailing_nl(lines: &[String]) -> String {
    if lines.is_empty() {
        String::new()
    } else {
        let mut out = lines.join("\n");
        out.push('\n');
        out
    }
}

impl EventsFile {
    pub fn load(trails_dir: &Path) -> Result<Self> {
        let path = trails_dir.join("events.md");
        if !path.exists() {
            let template = "# 事件池\n\n## 进行中\n\n## 待确认\n\n## 等待中\n\n## 折腾 / 脑洞池\n";
            write_atomic(&path, template)?;
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("读取 events.md 失败: {}", path.display()))?;
        Ok(Self {
            path,
            lines: split_lines_preserve(&raw),
        })
    }

    pub fn sections(&self) -> Vec<String> {
        let mut out = Vec::new();
        for line in &self.lines {
            if let Some((level, title)) = parse_heading(line) {
                if level == 2 {
                    out.push(title.to_string());
                }
            }
        }
        if out.is_empty() {
            out.push("进行中".to_string());
        }
        out
    }

    pub fn incomplete_items(&self) -> Vec<TaskLine> {
        let mut out = Vec::new();
        let mut current_h2 = String::new();
        let mut current_h3 = String::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if let Some((level, title)) = parse_heading(line) {
                if level == 2 {
                    current_h2 = title.to_string();
                    current_h3.clear();
                } else if level == 3 {
                    current_h3 = title.to_string();
                }
                continue;
            }
            if let Some((indent, _, checked, text)) = parse_task_line(line) {
                if !checked && !text.trim().is_empty() {
                    let section = match (current_h2.is_empty(), current_h3.is_empty()) {
                        (false, false) => format!("{current_h2} / {current_h3}"),
                        (false, true) => current_h2.clone(),
                        (true, false) => current_h3.clone(),
                        (true, true) => "未分组".to_string(),
                    };
                    out.push(TaskLine {
                        line_index: idx,
                        section,
                        indent,
                        checked,
                        text,
                    });
                }
            }
        }
        out
    }

    #[allow(dead_code)]
    pub fn all_items(&self) -> Vec<TaskLine> {
        let mut out = Vec::new();
        let mut current_section = String::new();
        for (idx, line) in self.lines.iter().enumerate() {
            if let Some((level, title)) = parse_heading(line) {
                if level >= 2 {
                    current_section = title.to_string();
                }
                continue;
            }
            if let Some((indent, _, checked, text)) = parse_task_line(line) {
                out.push(TaskLine {
                    line_index: idx,
                    section: if current_section.is_empty() {
                        "未分组".to_string()
                    } else {
                        current_section.clone()
                    },
                    indent,
                    checked,
                    text,
                });
            }
        }
        out
    }

    #[cfg(test)]
    pub fn set_checked(&mut self, line_index: usize, checked: bool) -> bool {
        if let Some(line) = self.lines.get_mut(line_index) {
            if parse_task_line(line).is_some() {
                *line = replace_checkbox_state(line, checked);
                return true;
            }
        }
        false
    }

    pub fn add_item(&mut self, section: Option<&str>, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let target_line = format!("- [ ] {trimmed}");

        let target_section = section.map(str::trim).filter(|s| !s.is_empty());
        let sec_start = if let Some(target) = target_section {
            self.lines.iter().position(|line| {
                parse_heading(line)
                    .map(|(lvl, title)| {
                        lvl == 2
                            && (title == target
                                || title.starts_with(&format!("{target}（"))
                                || title.starts_with(&format!("{target}(")))
                    })
                    .unwrap_or(false)
            })
        } else {
            self.lines
                .iter()
                .position(|line| matches!(parse_heading(line), Some((2, _))))
        };

        if let Some(start) = sec_start {
            // Find end of this ## section's direct items (stop before next H1/H2 or H3 subheading)
            let end = self.lines[start + 1..]
                .iter()
                .position(|line| matches!(parse_heading(line), Some((1..=3, _))))
                .map(|rel| start + 1 + rel)
                .unwrap_or(self.lines.len());

            // Insert after the last non-empty, non-blockquote line in the section
            let mut insert_at = end;
            while insert_at > start + 1 {
                let prev = self.lines[insert_at - 1].trim();
                if prev.is_empty() || prev.starts_with('>') {
                    insert_at -= 1;
                } else {
                    break;
                }
            }
            self.lines.insert(insert_at, target_line);
        } else {
            if !self.lines.is_empty() && !self.lines.last().unwrap().trim().is_empty() {
                self.lines.push(String::new());
            }
            let title = target_section.unwrap_or("进行中");
            self.lines.push(format!("## {title}"));
            self.lines.push(target_line);
        }
    }

    pub fn to_markdown(&self) -> String {
        join_lines_trailing_nl(&self.lines)
    }

    pub fn save(&self) -> Result<()> {
        write_atomic(&self.path, &self.to_markdown())
    }
}

impl RoutinesFile {
    pub fn load(trails_dir: &Path) -> Result<Self> {
        let path = trails_dir.join("routines.md");
        if !path.exists() {
            let template = "# 每日日常\n\n- [ ] 睡前：不带 iPad / 手机上床\n- [ ] 起床：醒后 30 分钟不看娱乐软件\n- [ ] 进入工作场：饭、果汁、图书馆（没图书馆就去固定书桌）\n";
            write_atomic(&path, template)?;
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("读取 routines.md 失败: {}", path.display()))?;
        let mut items = Vec::new();
        for line in raw.lines() {
            if let Some((_, _, _, text)) = parse_task_line(line) {
                if !text.trim().is_empty() {
                    items.push(text.trim().to_string());
                }
            }
        }
        Ok(Self { items })
    }
}

impl PoliciesFile {
    pub fn load(trails_dir: &Path) -> Result<Self> {
        let path = trails_dir.join("policies.md");
        if !path.exists() {
            let template = "# RSIP 国策树\n\n> 当前冻结：无\n";
            write_atomic(&path, template)?;
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("读取 policies.md 失败: {}", path.display()))?;
        Ok(Self::from_markdown(path, &raw))
    }

    pub fn from_markdown(path: PathBuf, raw: &str) -> Self {
        let lines = split_lines_preserve(raw);
        let mut file = Self {
            path,
            lines,
            freeze_status: "无".to_string(),
            nodes: Vec::new(),
        };
        file.reparse();
        file
    }

    fn reparse(&mut self) {
        self.freeze_status = "无".to_string();
        self.nodes.clear();

        let mut current_section = String::new();
        // Stack of (indent_cols, node_vec_index)
        let mut stack: Vec<(usize, usize)> = Vec::new();

        for (line_idx, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed
                .strip_prefix("> 当前冻结：")
                .or_else(|| trimmed.strip_prefix("> 当前冻结:"))
            {
                let val = rest.trim();
                self.freeze_status = if val.is_empty() {
                    "无".to_string()
                } else {
                    val.to_string()
                };
                continue;
            }
            if let Some((level, title)) = parse_heading(line) {
                if level >= 2 {
                    current_section = title.to_string();
                    stack.clear();
                }
                continue;
            }
            if let Some((indent_cols, _, checked, text)) = parse_task_line(line) {
                while let Some(&(top_indent, _)) = stack.last() {
                    if top_indent >= indent_cols {
                        stack.pop();
                    } else {
                        break;
                    }
                }
                let parent_index = stack.last().map(|&(_, idx)| idx);
                let depth = stack.len();
                let node_idx = self.nodes.len();
                self.nodes.push(PolicyNode {
                    line_index: line_idx,
                    section: if current_section.is_empty() {
                        "国策链".to_string()
                    } else {
                        current_section.clone()
                    },
                    indent_cols,
                    depth,
                    parent_index,
                    checked,
                    text,
                });
                stack.push((indent_cols, node_idx));
            }
        }
    }

    /// 切换指定节点勾选状态。
    /// - 勾选 (`true`)：仅勾选该节点。
    /// - 取消 (`false`)：RSIP 破条剪枝，自动级联取消该节点及其所有子孙节点。
    ///
    /// 返回被实际修改状态（含剪枝）的节点数量。
    pub fn toggle_by_line(&mut self, line_index: usize, checked: bool) -> usize {
        let Some(target_pos) = self.nodes.iter().position(|n| n.line_index == line_index) else {
            return 0;
        };

        let mut affected = vec![target_pos];
        if !checked {
            // Find all descendants via parent chain
            let mut i = target_pos + 1;
            while i < self.nodes.len() {
                if self.is_descendant(i, target_pos) {
                    affected.push(i);
                    i += 1;
                } else {
                    break;
                }
            }
        }

        let mut changed_count = 0usize;
        for node_pos in affected {
            let node = &mut self.nodes[node_pos];
            if node.checked != checked {
                node.checked = checked;
                self.lines[node.line_index] =
                    replace_checkbox_state(&self.lines[node.line_index], checked);
                changed_count += 1;
            }
        }
        changed_count
    }

    fn is_descendant(&self, candidate: usize, ancestor: usize) -> bool {
        let mut cur = self.nodes[candidate].parent_index;
        while let Some(p) = cur {
            if p == ancestor {
                return true;
            }
            cur = self.nodes[p].parent_index;
        }
        false
    }

    pub fn to_markdown(&self) -> String {
        join_lines_trailing_nl(&self.lines)
    }

    pub fn save(&self) -> Result<()> {
        write_atomic(&self.path, &self.to_markdown())
    }
}

impl DailyFile {
    pub fn load_or_create(trails_dir: &Path, date: NaiveDate, routines: &[String]) -> Result<Self> {
        let daily_dir = trails_dir.join("daily");
        fs::create_dir_all(&daily_dir)
            .with_context(|| format!("创建 daily 目录失败: {}", daily_dir.display()))?;
        let path = daily_dir.join(format!("{}.md", date.format("%Y-%m-%d")));
        if !path.exists() {
            let content = Self::render_initial(date, routines);
            write_atomic(&path, &content)?;
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("读取 daily 文件失败: {}", path.display()))?;
        Ok(Self {
            path,
            lines: split_lines_preserve(&raw),
        })
    }

    pub fn load_if_exists(trails_dir: &Path, date: NaiveDate) -> Result<Option<Self>> {
        let path = trails_dir
            .join("daily")
            .join(format!("{}.md", date.format("%Y-%m-%d")));
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("读取 daily 文件失败: {}", path.display()))?;
        Ok(Some(Self {
            path,
            lines: split_lines_preserve(&raw),
        }))
    }

    pub fn from_markdown(_date: NaiveDate, path: PathBuf, raw: &str) -> Self {
        Self {
            path,
            lines: split_lines_preserve(raw),
        }
    }

    pub fn render_initial(date: NaiveDate, routines: &[String]) -> String {
        let mut out = format!("# {}\n\n## 今日聚焦\n\n## 每日日常\n", date.format("%Y-%m-%d"));
        for item in routines {
            out.push_str(&format!("- [ ] {item}\n"));
        }
        out.push_str("\n## 记录与总结\n");
        out
    }

    fn section_range(&self, heading_title: &str) -> Option<(usize, usize)> {
        let start = self.lines.iter().position(|line| {
            parse_heading(line)
                .map(|(lvl, t)| lvl == 2 && t == heading_title)
                .unwrap_or(false)
        })?;
        let end = self.lines[start + 1..]
            .iter()
            .position(|line| matches!(parse_heading(line), Some((1..=2, _))))
            .map(|rel| start + 1 + rel)
            .unwrap_or(self.lines.len());
        Some((start, end))
    }

    fn ensure_section(&mut self, heading_title: &str) -> (usize, usize) {
        if let Some(r) = self.section_range(heading_title) {
            return r;
        }
        if !self.lines.is_empty() && !self.lines.last().unwrap().trim().is_empty() {
            self.lines.push(String::new());
        }
        let start = self.lines.len();
        self.lines.push(format!("## {heading_title}"));
        (start, self.lines.len())
    }

    fn section_tasks(&self, heading_title: &str) -> Vec<TaskLine> {
        let Some((start, end)) = self.section_range(heading_title) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for idx in (start + 1)..end {
            if let Some((indent, _, checked, text)) = parse_task_line(&self.lines[idx]) {
                out.push(TaskLine {
                    line_index: idx,
                    section: heading_title.to_string(),
                    indent,
                    checked,
                    text,
                });
            }
        }
        out
    }

    pub fn focus_items(&self) -> Vec<TaskLine> {
        self.section_tasks("今日聚焦")
            .into_iter()
            .filter(|t| !t.text.trim().is_empty())
            .collect()
    }

    pub fn routine_items(&self) -> Vec<TaskLine> {
        self.section_tasks("每日日常")
            .into_iter()
            .filter(|t| !t.text.trim().is_empty())
            .collect()
    }

    pub fn is_planned(&self) -> bool {
        !self.focus_items().is_empty()
    }

    pub fn records(&self) -> Vec<RecordEntry> {
        let Some((start, end)) = self.section_range("记录与总结") else {
            return Vec::new();
        };
        let mut entries: Vec<RecordEntry> = Vec::new();
        for idx in (start + 1)..end {
            let line = &self.lines[idx];
            if line.trim().is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("- ") {
                let (time, text) = split_leading_time(rest.trim());
                entries.push(RecordEntry { time, text });
            } else if line.starts_with("  ") {
                if let Some(last) = entries.last_mut() {
                    last.text.push('\n');
                    last.text.push_str(line.trim_start());
                } else {
                    entries.push(RecordEntry {
                        time: None,
                        text: line.trim().to_string(),
                    });
                }
            } else {
                entries.push(RecordEntry {
                    time: None,
                    text: line.trim().to_string(),
                });
            }
        }
        entries
    }

    pub fn add_focus(&mut self, text: &str) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return false;
        }
        let (start, end) = self.ensure_section("今日聚焦");
        let mut insert_at = end;
        while insert_at > start + 1 && self.lines[insert_at - 1].trim().is_empty() {
            insert_at -= 1;
        }
        self.lines.insert(insert_at, format!("- [ ] {trimmed}"));
        true
    }

    pub fn remove_focus(&mut self, line_index: usize) -> bool {
        let Some((start, end)) = self.section_range("今日聚焦") else {
            return false;
        };
        if line_index > start && line_index < end && parse_task_line(&self.lines[line_index]).is_some()
        {
            self.lines.remove(line_index);
            return true;
        }
        false
    }

    pub fn set_task_checked(&mut self, line_index: usize, checked: bool) -> bool {
        if let Some(line) = self.lines.get_mut(line_index) {
            if parse_task_line(line).is_some() {
                *line = replace_checkbox_state(line, checked);
                return true;
            }
        }
        false
    }

    pub fn append_record(&mut self, time_hhmm: &str, text: &str) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return false;
        }
        let (start, end) = self.ensure_section("记录与总结");
        let mut insert_at = end;
        while insert_at > start + 1 && self.lines[insert_at - 1].trim().is_empty() {
            insert_at -= 1;
        }
        let mut new_lines = Vec::new();
        for (i, part) in trimmed.lines().enumerate() {
            if i == 0 {
                new_lines.push(format!("- {time_hhmm} {part}"));
            } else {
                new_lines.push(format!("  {part}"));
            }
        }
        for (offset, nl) in new_lines.into_iter().enumerate() {
            self.lines.insert(insert_at + offset, nl);
        }
        true
    }

    pub fn to_markdown(&self) -> String {
        join_lines_trailing_nl(&self.lines)
    }

    pub fn save(&self) -> Result<()> {
        write_atomic(&self.path, &self.to_markdown())
    }
}

fn split_leading_time(s: &str) -> (Option<String>, String) {
    let bytes = s.as_bytes();
    if bytes.len() >= 5
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b':'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
    {
        let time = s[..5].to_string();
        let rest = s[5..].trim_start().to_string();
        (Some(time), rest)
    } else {
        (None, s.to_string())
    }
}

pub fn previous_day_incomplete_focus(
    trails_dir: &Path,
    today: NaiveDate,
) -> Result<Vec<PreviousFocusItem>> {
    let daily_dir = trails_dir.join("daily");
    if !daily_dir.exists() {
        return Ok(Vec::new());
    }
    let mut latest: Option<(NaiveDate, PathBuf)> = None;
    for entry in fs::read_dir(&daily_dir)? {
        let Ok(entry) = entry else { continue };
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(date) = NaiveDate::parse_from_str(stem, "%Y-%m-%d") else {
            continue;
        };
        if date < today {
            match &latest {
                Some((prev_date, _)) if date <= *prev_date => {}
                _ => latest = Some((date, path)),
            }
        }
    }

    let Some((date, path)) = latest else {
        return Ok(Vec::new());
    };
    let raw = fs::read_to_string(&path)?;
    let daily = DailyFile::from_markdown(date, path, &raw);
    Ok(daily
        .focus_items()
        .into_iter()
        .filter(|t| !t.checked)
        .map(|t| PreviousFocusItem {
            date,
            text: t.text,
        })
        .collect())
}
