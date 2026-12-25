use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{Local, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use rusqlite::{params, Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::config::{write_atomic, AppPaths, CompiledTitleRule, Config};
use crate::trails::{DailyFile, RoutinesFile};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BucketTotal {
    pub bucket: String,
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineSegment {
    pub start_ts: i64,
    pub end_ts: i64,
    pub start_sec_of_day: f64,
    pub end_sec_of_day: f64,
    pub app_id: String,
    pub title: String,
    pub bucket: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DaySummary {
    pub date: String,
    pub total_seconds: i64,
    pub buckets: Vec<BucketTotal>,
    pub segments: Vec<TimelineSegment>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSession {
    pub start_ts: i64,
    pub end_ts: i64,
    pub app_id: String,
    pub title: String,
    pub bucket: String,
}

pub struct ScreentimeDb {
    conn: Connection,
}

impl ScreentimeDb {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("创建数据库目录失败: {}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .with_context(|| format!("打开 SQLite 失败: {}", path.display()))?;
        Self::init_conn(conn)
    }

    /// 只读方式打开数据库（供 UI 定期刷新复用，不执行 WAL/DDL 避免写锁竞争）。
    pub fn open_readonly(path: &Path) -> Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("只读打开 SQLite 失败: {}", path.display()))?;
        conn.busy_timeout(std::time::Duration::from_millis(250))?;
        Ok(Some(Self { conn }))
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_conn(conn)
    }

    fn init_conn(conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.busy_timeout(std::time::Duration::from_millis(3000))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS intervals (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                start_ts INTEGER NOT NULL,
                end_ts INTEGER NOT NULL,
                app_id TEXT NOT NULL,
                title TEXT NOT NULL,
                bucket TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_intervals_start_end ON intervals(start_ts, end_ts);",
        )?;
        Ok(Self { conn })
    }

    /// 写入区间（自动按本地 00:00 跨日切分，丢弃长度 <= 0 的区间）。
    /// 返回写入的最后一条记录 rowid（供实时 flush 原地更新使用）。
    pub fn insert_interval(
        &self,
        start_ts: i64,
        end_ts: i64,
        app_id: &str,
        title: &str,
        bucket: &str,
    ) -> Result<Option<(i64, i64)>> {
        if end_ts <= start_ts {
            return Ok(None);
        }
        let chunks = split_interval_by_local_day(start_ts, end_ts);
        let mut last = None;
        for (s, e) in chunks {
            if e <= s {
                continue;
            }
            self.conn.execute(
                "INSERT INTO intervals (start_ts, end_ts, app_id, title, bucket)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![s, e, app_id, title, bucket],
            )?;
            last = Some((self.conn.last_insert_rowid(), s));
        }
        Ok(last)
    }

    pub fn update_interval_end(&self, row_id: i64, end_ts: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE intervals SET end_ts = ?1 WHERE id = ?2",
            params![end_ts, row_id],
        )?;
        Ok(())
    }

    pub fn query_day(
        &self,
        date: NaiveDate,
        day_start_hour: u32,
        live: Option<&LiveSession>,
    ) -> Result<DaySummary> {
        let (day_start, day_end) = logical_day_bounds(date, day_start_hour);
        let mut stmt = self.conn.prepare(
            "SELECT start_ts, end_ts, app_id, title, bucket
             FROM intervals
             WHERE end_ts > ?1 AND start_ts < ?2
             ORDER BY start_ts ASC",
        )?;

        let mut segments = Vec::new();
        let rows = stmt.query_map(params![day_start, day_end], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;

        for row in rows {
            let (s, e, app_id, title, bucket) = row?;
            if let Some(seg) = clip_segment(s, e, day_start, day_end, app_id, title, bucket) {
                segments.push(seg);
            }
        }

        // 合并 daemon 尚未 flush 到 DB 的实时片段（按已入库尾端去重）
        if let Some(lv) = live {
            if lv.end_ts > lv.start_ts {
                let effective_start = segments
                    .iter()
                    .filter(|seg| seg.bucket == lv.bucket && seg.app_id == lv.app_id && seg.title == lv.title)
                    .map(|seg| seg.end_ts)
                    .filter(|&end| end >= lv.start_ts && end <= lv.end_ts)
                    .max()
                    .unwrap_or(lv.start_ts);
                if let Some(seg) = clip_segment(
                    effective_start,
                    lv.end_ts,
                    day_start,
                    day_end,
                    lv.app_id.clone(),
                    lv.title.clone(),
                    lv.bucket.clone(),
                ) {
                    // 若与上一段同应用且紧邻，则直接延长避免时间轴碎裂
                    if let Some(last) = segments.last_mut() {
                        if last.bucket == seg.bucket
                            && last.app_id == seg.app_id
                            && last.title == seg.title
                            && (seg.start_ts - last.end_ts).abs() <= 2
                        {
                            last.end_ts = seg.end_ts;
                            last.end_sec_of_day = seg.end_sec_of_day;
                        } else {
                            segments.push(seg);
                        }
                    } else {
                        segments.push(seg);
                    }
                }
            }
        }

        let mut totals: HashMap<String, i64> = HashMap::new();
        let mut total_seconds = 0i64;
        for seg in &segments {
            let dur = (seg.end_ts - seg.start_ts).max(0);
            total_seconds += dur;
            *totals.entry(seg.bucket.clone()).or_insert(0) += dur;
        }

        let mut buckets: Vec<BucketTotal> = totals
            .into_iter()
            .map(|(bucket, seconds)| BucketTotal { bucket, seconds })
            .collect();
        buckets.sort_by(|a, b| b.seconds.cmp(&a.seconds).then_with(|| a.bucket.cmp(&b.bucket)));

        Ok(DaySummary {
            date: date.format("%Y-%m-%d").to_string(),
            total_seconds,
            buckets,
            segments,
        })
    }

    /// 列出数据库中有活跃区间记录的所有逻辑日期（升序）。
    pub fn distinct_logical_dates(&self, day_start_hour: u32) -> Result<Vec<NaiveDate>> {
        let mut stmt = self
            .conn
            .prepare("SELECT start_ts, end_ts FROM intervals WHERE end_ts > start_ts")?;
        let mut dates = BTreeSet::new();
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?;
        for row in rows {
            let (s, e) = row?;
            dates.insert(logical_date_for_ts(s, day_start_hour));
            dates.insert(logical_date_for_ts(e.saturating_sub(1), day_start_hour));
        }
        Ok(dates.into_iter().collect())
    }
}

pub fn format_screentime_markdown(summary: &DaySummary, day_start_hour: u32) -> Vec<String> {
    let start_h = day_start_hour % 24;
    let range = if start_h == 0 {
        "00:00 → 24:00".to_string()
    } else {
        format!("{start_h:02}:00 → 次日 {start_h:02}:00")
    };
    let mut lines = vec![format!(
        "- 总活跃时长：{}（{}）",
        format_duration_compact(summary.total_seconds),
        range
    )];
    if summary.buckets.is_empty() {
        lines.push("- 暂无应用记录".to_string());
        return lines;
    }
    let total_f = summary.total_seconds.max(1) as f64;
    for b in summary.buckets.iter().take(20) {
        let pct = (b.seconds as f64 / total_f) * 100.0;
        lines.push(format!(
            "- {}：{} ({:.0}%)",
            b.bucket,
            format_duration_compact(b.seconds),
            pct
        ));
    }
    lines
}

/// 将指定逻辑日期的屏幕使用时间留档：
/// 1. 写入完整结构化 JSON 至 `~/.local/state/reminder/archive/YYYY-MM-DD.json`；
/// 2. 幂等更新 `trails/daily/YYYY-MM-DD.md` 中的 `## 屏幕使用时间` 小节。
///
/// 当当天总活跃时长为 0 时不生成空归档，返回 `Ok(false)`。
pub fn archive_day(
    db: &ScreentimeDb,
    paths: &AppPaths,
    config: &Config,
    date: NaiveDate,
    live: Option<&LiveSession>,
    create_daily_if_missing: bool,
) -> Result<bool> {
    let day_start_hour = config.day_start_hour();
    let summary = db.query_day(date, day_start_hour, live)?;
    if summary.total_seconds <= 0 {
        return Ok(false);
    }

    paths.ensure_dirs()?;
    let json_path = paths.archive_dir.join(format!("{}.json", summary.date));
    let json_data = serde_json::to_string_pretty(&summary).context("序列化屏幕时间归档 JSON 失败")?;
    write_atomic(&json_path, &json_data)?;

    let trails_dir = config.resolved_trails_dir();
    let md_lines = format_screentime_markdown(&summary, day_start_hour);
    if let Some(mut daily) = DailyFile::load_if_exists(&trails_dir, date)? {
        daily.set_screentime_section(&md_lines);
        daily.save()?;
    } else if create_daily_if_missing {
        let routines = RoutinesFile::load(&trails_dir)
            .map(|r| r.items)
            .unwrap_or_default();
        let mut daily = DailyFile::load_or_create(&trails_dir, date, &routines)?;
        daily.set_screentime_section(&md_lines);
        daily.save()?;
    }
    Ok(true)
}

/// 优先从 SQLite 查询指定逻辑日期；若 SQLite 无记录，自动回退读取 JSON 历史归档。
pub fn load_day_summary(
    db: Option<&ScreentimeDb>,
    paths: &AppPaths,
    date: NaiveDate,
    day_start_hour: u32,
    live: Option<&LiveSession>,
) -> DaySummary {
    if let Some(db) = db {
        if let Ok(summary) = db.query_day(date, day_start_hour, live) {
            if summary.total_seconds > 0 || !summary.segments.is_empty() {
                return summary;
            }
        }
    }
    let date_str = date.format("%Y-%m-%d").to_string();
    let json_path = paths.archive_dir.join(format!("{date_str}.json"));
    if let Ok(raw) = std::fs::read_to_string(&json_path) {
        if let Ok(summary) = serde_json::from_str::<DaySummary>(&raw) {
            return summary;
        }
    }
    DaySummary {
        date: date_str,
        total_seconds: 0,
        buckets: Vec::new(),
        segments: Vec::new(),
    }
}

fn clip_segment(
    start_ts: i64,
    end_ts: i64,
    day_start: i64,
    day_end: i64,
    app_id: String,
    title: String,
    bucket: String,
) -> Option<TimelineSegment> {
    let cs = start_ts.max(day_start);
    let ce = end_ts.min(day_end);
    if ce <= cs {
        return None;
    }
    let span = (day_end - day_start).max(1) as f64;
    let start_sec_of_day = ((cs - day_start) as f64 / span) * 86_400.0;
    let end_sec_of_day = ((ce - day_start) as f64 / span) * 86_400.0;
    Some(TimelineSegment {
        start_ts: cs,
        end_ts: ce,
        start_sec_of_day,
        end_sec_of_day,
        app_id,
        title,
        bucket,
    })
}

pub fn local_day_start_ts(date: NaiveDate, day_start_hour: u32) -> i64 {
    let h = day_start_hour % 24;
    let naive = NaiveDateTime::new(date, NaiveTime::from_hms_opt(h, 0, 0).expect("valid time"));
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => dt.timestamp(),
        LocalResult::Ambiguous(dt, _) => dt.timestamp(),
        LocalResult::None => naive.and_utc().timestamp(),
    }
}

#[cfg(test)]
pub fn local_midnight_ts(date: NaiveDate) -> i64 {
    local_day_start_ts(date, 0)
}

pub fn logical_day_bounds(date: NaiveDate, day_start_hour: u32) -> (i64, i64) {
    let start = local_day_start_ts(date, day_start_hour);
    let next_date = date.succ_opt().unwrap_or(date);
    let end = local_day_start_ts(next_date, day_start_hour).max(start + 1);
    (start, end)
}

pub fn local_day_bounds(date: NaiveDate) -> (i64, i64) {
    logical_day_bounds(date, 0)
}

pub fn local_date_for_ts(ts: i64) -> NaiveDate {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_else(|| Local::now().date_naive())
}

/// 按 `day_start_hour`（例如 6 点）归属逻辑日期：凌晨 00:00~05:59 仍算作前一天。
pub fn logical_date_for_ts(ts: i64, day_start_hour: u32) -> NaiveDate {
    let h = day_start_hour % 24;
    if let Some(dt) = Local.timestamp_opt(ts, 0).single() {
        let date = dt.date_naive();
        if dt.hour() < h {
            date.pred_opt().unwrap_or(date)
        } else {
            date
        }
    } else {
        Local::now().date_naive()
    }
}

pub fn logical_today(day_start_hour: u32) -> NaiveDate {
    logical_date_for_ts(Local::now().timestamp(), day_start_hour)
}

pub fn split_interval_by_local_day(start_ts: i64, end_ts: i64) -> Vec<(i64, i64)> {
    if end_ts <= start_ts {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cur = start_ts;
    while cur < end_ts {
        let day = local_date_for_ts(cur);
        let (_, next_midnight) = local_day_bounds(day);
        let chunk_end = end_ts.min(next_midnight);
        if chunk_end <= cur {
            out.push((cur, end_ts));
            break;
        }
        out.push((cur, chunk_end));
        cur = chunk_end;
    }
    out
}

pub fn format_duration_compact(seconds: i64) -> String {
    let s = seconds.max(0);
    let hours = s / 3600;
    let mins = (s % 3600) / 60;
    let secs = s % 60;
    if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else if mins > 0 {
        format!("{mins}m")
    } else {
        format!("{secs}s")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveWindow {
    pub app_id: String,
    pub title: String,
}

#[derive(Debug)]
struct ActiveRecord {
    app_id: String,
    title: String,
    bucket: String,
    start_ts: i64,
    last_flushed_row: Option<(i64, i64)>, // (row_id, row_start_ts)
}

pub struct ActiveSessionTracker {
    db: ScreentimeDb,
    config: Config,
    compiled_rules: Vec<CompiledTitleRule>,
    current: Option<ActiveRecord>,
    paused: bool,
    pending_window: Option<ActiveWindow>,
}

impl ActiveSessionTracker {
    pub fn new(db: ScreentimeDb, config: Config) -> Self {
        let compiled_rules = config.compile_title_rules();
        Self {
            db,
            config,
            compiled_rules,
            current: None,
            paused: false,
            pending_window: None,
        }
    }

    pub fn db(&self) -> &ScreentimeDb {
        &self.db
    }

    pub fn set_focus(&mut self, window: Option<ActiveWindow>, now_ts: i64) -> Result<()> {
        self.pending_window = window.clone();
        if self.paused {
            return Ok(());
        }
        if let Some(cur) = &self.current {
            if let Some(w) = &window {
                if cur.app_id == w.app_id && cur.title == w.title {
                    return Ok(());
                }
            }
        }
        self.flush_and_clear(now_ts)?;
        if let Some(w) = window {
            let bucket = self
                .config
                .classify_bucket(&self.compiled_rules, &w.app_id, &w.title);
            self.current = Some(ActiveRecord {
                app_id: w.app_id,
                title: w.title,
                bucket,
                start_ts: now_ts,
                last_flushed_row: None,
            });
        }
        Ok(())
    }

    pub fn pause(&mut self, now_ts: i64) -> Result<()> {
        self.paused = true;
        self.flush_and_clear(now_ts)
    }

    pub fn resume(&mut self, now_ts: i64) -> Result<()> {
        self.paused = false;
        if let Some(w) = self.pending_window.clone() {
            let bucket = self
                .config
                .classify_bucket(&self.compiled_rules, &w.app_id, &w.title);
            self.current = Some(ActiveRecord {
                app_id: w.app_id,
                title: w.title,
                bucket,
                start_ts: now_ts,
                last_flushed_row: None,
            });
        }
        Ok(())
    }

    pub fn flush(&mut self, now_ts: i64) -> Result<()> {
        let Some(rec) = self.current.as_mut() else {
            return Ok(());
        };
        if now_ts <= rec.start_ts {
            return Ok(());
        }

        let start_day = local_date_for_ts(rec.start_ts);
        let now_day = local_date_for_ts(now_ts);

        if let Some((row_id, row_start_ts)) = rec.last_flushed_row {
            let row_day = local_date_for_ts(row_start_ts);
            if row_day == now_day {
                self.db.update_interval_end(row_id, now_ts)?;
                return Ok(());
            } else {
                // 跨过午夜：先封口旧日期行到当日 24:00，再为后续区间插入新行
                let (_, day_end) = local_day_bounds(row_day);
                self.db.update_interval_end(row_id, day_end)?;
                rec.start_ts = day_end;
                rec.last_flushed_row = self.db.insert_interval(
                    rec.start_ts,
                    now_ts,
                    &rec.app_id,
                    &rec.title,
                    &rec.bucket,
                )?;
                return Ok(());
            }
        }

        let _ = start_day;
        rec.last_flushed_row = self.db.insert_interval(
            rec.start_ts,
            now_ts,
            &rec.app_id,
            &rec.title,
            &rec.bucket,
        )?;
        if let Some((_, row_start)) = rec.last_flushed_row {
            rec.start_ts = row_start;
        }
        Ok(())
    }

    pub fn flush_and_clear(&mut self, now_ts: i64) -> Result<()> {
        self.flush(now_ts)?;
        self.current = None;
        Ok(())
    }

    pub fn live_session(&self, now_ts: i64) -> Option<LiveSession> {
        let rec = self.current.as_ref()?;
        if now_ts <= rec.start_ts {
            return None;
        }
        Some(LiveSession {
            start_ts: rec.start_ts,
            end_ts: now_ts,
            app_id: rec.app_id.clone(),
            title: rec.title.clone(),
            bucket: rec.bucket.clone(),
        })
    }
}
