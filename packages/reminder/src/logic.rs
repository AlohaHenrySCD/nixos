use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    Plan,
    Check,
    Record,
}

impl Tab {
    pub fn as_str(self) -> &'static str {
        match self {
            Tab::Plan => "plan",
            Tab::Check => "check",
            Tab::Record => "record",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RhythmAction {
    PauseScreentime { at_ts: i64 },
    ResumeScreentime,
    NotifyHourly { minutes: u64 },
    OpenUi { tab: Tab },
}

#[derive(Debug, Clone)]
pub struct RhythmStateMachine {
    locked: bool,
    sleeping: bool,
    active_seconds: u64,
    hourly_reminder_secs: u64,
    unlock_cooldown_secs: u64,
    last_unlock_open_ts: Option<i64>,
}

impl RhythmStateMachine {
    pub fn new(hourly_reminder_minutes: u64, unlock_cooldown_seconds: u64) -> Self {
        Self {
            locked: false,
            sleeping: false,
            active_seconds: 0,
            hourly_reminder_secs: hourly_reminder_minutes.max(1) * 60,
            unlock_cooldown_secs: unlock_cooldown_seconds,
            last_unlock_open_ts: None,
        }
    }

    pub fn is_paused(&self) -> bool {
        self.locked || self.sleeping
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn active_seconds(&self) -> u64 {
        self.active_seconds
    }

    pub fn on_lock_changed(
        &mut self,
        now_locked: bool,
        now_ts: i64,
        is_planned: bool,
    ) -> Vec<RhythmAction> {
        if now_locked == self.locked {
            return Vec::new();
        }
        let was_paused = self.is_paused();
        self.locked = now_locked;
        let is_paused = self.is_paused();

        let mut actions = Vec::new();
        if now_locked {
            self.active_seconds = 0;
            if !was_paused {
                actions.push(RhythmAction::PauseScreentime { at_ts: now_ts });
            }
        } else {
            self.active_seconds = 0;
            if was_paused && !is_paused {
                actions.push(RhythmAction::ResumeScreentime);
                if let Some(tab) = self.evaluate_unlock_open(now_ts, is_planned, false) {
                    actions.push(RhythmAction::OpenUi { tab });
                }
            }
        }
        actions
    }

    pub fn on_sleep_changed(
        &mut self,
        now_sleeping: bool,
        now_ts: i64,
        is_planned: bool,
    ) -> Vec<RhythmAction> {
        if now_sleeping == self.sleeping {
            return Vec::new();
        }
        let was_paused = self.is_paused();
        self.sleeping = now_sleeping;
        let is_paused = self.is_paused();

        let mut actions = Vec::new();
        if now_sleeping {
            self.active_seconds = 0;
            if !was_paused {
                actions.push(RhythmAction::PauseScreentime { at_ts: now_ts });
            }
        } else {
            self.active_seconds = 0;
            if was_paused && !is_paused {
                actions.push(RhythmAction::ResumeScreentime);
                if let Some(tab) = self.evaluate_unlock_open(now_ts, is_planned, false) {
                    actions.push(RhythmAction::OpenUi { tab });
                }
            }
        }
        actions
    }

    /// 供壁钟跳变兜底（如未能收到 login1 PrepareForSleep 信号）：
    /// 使用跳变前的 `prev_wall_ts` 结算并暂停统计（避免把整段休眠时间算入活跃时长），
    /// 再按唤醒后的 `now_ts` 恢复统计并触发解锁判定。
    pub fn on_resume_after_clock_jump(
        &mut self,
        prev_wall_ts: i64,
        now_ts: i64,
        is_planned: bool,
    ) -> Vec<RhythmAction> {
        self.active_seconds = 0;
        let mut actions = vec![RhythmAction::PauseScreentime { at_ts: prev_wall_ts }];
        if !self.is_paused() {
            actions.push(RhythmAction::ResumeScreentime);
            if let Some(tab) = self.evaluate_unlock_open(now_ts, is_planned, false) {
                actions.push(RhythmAction::OpenUi { tab });
            }
        }
        actions
    }

    pub fn on_manual_unlock(
        &mut self,
        now_ts: i64,
        is_planned: bool,
        bypass_cooldown: bool,
    ) -> Option<Tab> {
        self.active_seconds = 0;
        self.evaluate_unlock_open(now_ts, is_planned, bypass_cooldown)
    }

    pub fn on_tick(&mut self, delta_secs: u64) -> Vec<RhythmAction> {
        if self.is_paused() {
            return Vec::new();
        }
        self.active_seconds = self.active_seconds.saturating_add(delta_secs);
        if self.active_seconds >= self.hourly_reminder_secs {
            let minutes = self.hourly_reminder_secs / 60;
            self.active_seconds = 0;
            return vec![RhythmAction::NotifyHourly { minutes }];
        }
        Vec::new()
    }

    fn evaluate_unlock_open(
        &mut self,
        now_ts: i64,
        is_planned: bool,
        bypass_cooldown: bool,
    ) -> Option<Tab> {
        if !bypass_cooldown {
            if let Some(last) = self.last_unlock_open_ts {
                if now_ts.saturating_sub(last) < self.unlock_cooldown_secs as i64 {
                    return None;
                }
            }
        }
        self.last_unlock_open_ts = Some(now_ts);
        Some(if is_planned { Tab::Check } else { Tab::Plan })
    }
}

/// 若壁钟推进远大于单调时钟推进（如差值超过 20 秒），判定系统经历了挂起/休眠。
pub fn is_sleep_jump(wall_delta_secs: i64, mono_delta_secs: i64) -> bool {
    wall_delta_secs - mono_delta_secs > 20
}
