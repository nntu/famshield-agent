use crate::policy::DayOfWeek;
use chrono::{DateTime, Datelike, Duration, Local, Timelike, Weekday};
use serde::{Deserialize, Serialize};

/// Operating mode for the weekly network schedule / kill-switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NetworkScheduleMode {
    /// Always block network traffic, ONLY allow during configured time windows.
    AllowOnlyInWindows,
    /// Always allow network traffic, ONLY block during configured time windows.
    #[default]
    BlockOnlyInWindows,
}

/// A weekly recurring time window for network scheduling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkScheduleWindow {
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    pub days: Vec<DayOfWeek>,
    /// Start time in 24h "HH:MM" format (local time).
    pub start: String,
    /// End time in 24h "HH:MM" format (local time; "24:00" supported for end of day).
    pub end: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

/// Same-day temporary override ("Chỉ hôm nay thôi") that expires automatically after midnight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TodayOverride {
    /// Local date in "YYYY-MM-DD" format.
    pub date: String,
    /// Extra daily screen-time/app quota minutes granted for today only (0..=720).
    #[serde(default)]
    pub extra_quota_minutes: u32,
    /// Delay bedtime / block-window start by N minutes today (0..=360).
    #[serde(default)]
    pub bedtime_extension_minutes: u32,
    /// Disable bedtime / network block schedule for the rest of today.
    #[serde(default)]
    pub disable_bedtime_today: bool,
}

impl TodayOverride {
    /// Returns true if this override applies to the local date of `now`.
    pub fn is_active_for(&self, now: DateTime<Local>) -> bool {
        self.date.trim() == now.format("%Y-%m-%d").to_string()
    }

    /// Returns extra quota minutes if active today, clamped to 0..=720.
    pub fn effective_extra_quota_minutes(&self, now: DateTime<Local>) -> u32 {
        if self.is_active_for(now) {
            self.extra_quota_minutes.min(720)
        } else {
            0
        }
    }
}

/// Persisted weekly network schedule configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkScheduleConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub mode: NetworkScheduleMode,
    #[serde(default)]
    pub windows: Vec<NetworkScheduleWindow>,
    /// Also block DNS resolution (local proxy & upstream) when network is blocked.
    #[serde(default = "default_true")]
    pub block_dns: bool,
    /// Keep private LAN ranges (10/8, 172.16/12, 192.168/16, 169.254/16) reachable when blocked.
    #[serde(default = "default_true")]
    pub allow_lan: bool,
    /// Keep Cloud Server & NATS reachable so remote parent override remains possible.
    #[serde(default = "default_true")]
    pub bypass_cloud: bool,
    /// Temporary override: allow all network access until this Unix timestamp (seconds).
    #[serde(default)]
    pub override_allow_until: Option<i64>,
    /// Same-day override ("Chỉ hôm nay thôi") for quota & bedtime.
    #[serde(default)]
    pub today_override: Option<TodayOverride>,
}

impl Default for NetworkScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: Vec::new(),
            block_dns: true,
            allow_lan: true,
            bypass_cloud: true,
            override_allow_until: None,
            today_override: None,
        }
    }
}

/// Result of evaluating a `NetworkScheduleConfig` at a point in local time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkScheduleEvaluation {
    pub should_block: bool,
    pub should_block_dns: bool,
    pub in_active_window: bool,
    pub override_active: bool,
    pub matched_window: Option<NetworkScheduleWindow>,
}

/// Parses `"HH:MM"` into minutes since midnight (`0..=1440`).
/// Supports `"24:00"` as `1440`.
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let trimmed = s.trim();
    let (h_str, m_str) = trimmed.split_once(':')?;
    if h_str.len() != 2 || m_str.len() != 2 {
        return None;
    }
    let h: u32 = h_str.parse().ok()?;
    let m: u32 = m_str.parse().ok()?;
    if h == 24 && m == 0 {
        return Some(1440);
    }
    if h >= 24 || m >= 60 {
        return None;
    }
    Some(h * 60 + m)
}

/// Converts a `chrono::Weekday` into `DayOfWeek`.
pub fn weekday_to_day(w: Weekday) -> DayOfWeek {
    match w {
        Weekday::Mon => DayOfWeek::Mon,
        Weekday::Tue => DayOfWeek::Tue,
        Weekday::Wed => DayOfWeek::Wed,
        Weekday::Thu => DayOfWeek::Thu,
        Weekday::Fri => DayOfWeek::Fri,
        Weekday::Sat => DayOfWeek::Sat,
        Weekday::Sun => DayOfWeek::Sun,
    }
}

impl NetworkScheduleConfig {
    /// Validates all windows in the schedule configuration.
    pub fn validate(&self) -> Result<(), String> {
        for (idx, w) in self.windows.iter().enumerate() {
            if w.id.trim().is_empty() {
                return Err(format!("Khung giờ #{} thiếu ID", idx + 1));
            }
            if w.days.is_empty() {
                return Err(format!(
                    "Khung giờ '{}' phải chọn ít nhất 1 ngày trong tuần",
                    w.label.as_deref().unwrap_or(&w.id)
                ));
            }
            let start = parse_hhmm(&w.start).ok_or_else(|| {
                format!("Giờ bắt đầu '{}' không hợp lệ (định dạng HH:MM)", w.start)
            })?;
            let end = parse_hhmm(&w.end).ok_or_else(|| {
                format!("Giờ kết thúc '{}' không hợp lệ (định dạng HH:MM)", w.end)
            })?;
            if start == end {
                return Err(format!(
                    "Giờ bắt đầu và kết thúc không được trùng nhau ({})",
                    w.start
                ));
            }
        }
        Ok(())
    }
}

fn window_matches_local_time(
    window: &NetworkScheduleWindow,
    now: DateTime<Local>,
    start_delay_minutes: u32,
) -> bool {
    if !window.enabled {
        return false;
    }
    let Some(raw_start_mins) = parse_hhmm(&window.start) else {
        return false;
    };
    let Some(end_mins) = parse_hhmm(&window.end) else {
        return false;
    };
    if raw_start_mins == end_mins {
        return false;
    }

    let today = weekday_to_day(now.weekday());
    let yesterday = weekday_to_day((now - Duration::days(1)).weekday());
    let now_mins = now.hour() * 60 + now.minute();
    let delay = start_delay_minutes.min(360);

    if raw_start_mins < end_mins {
        // Same-day window, e.g., 08:00 - 11:30
        let start_mins = raw_start_mins.saturating_add(delay);
        if start_mins >= end_mins {
            return false;
        }
        window.days.contains(&today) && now_mins >= start_mins && now_mins < end_mins
    } else {
        // Overnight window, e.g., 22:00 - 06:00
        let shifted = raw_start_mins + delay;
        if shifted >= 1440 {
            // Delayed past midnight into the next morning (e.g. 23:30 + 60m -> 00:30 - 06:00)
            let next_day_start = shifted - 1440;
            if next_day_start >= end_mins {
                return false;
            }
            window.days.contains(&yesterday) && now_mins >= next_day_start && now_mins < end_mins
        } else {
            (window.days.contains(&today) && now_mins >= shifted)
                || (window.days.contains(&yesterday) && now_mins < end_mins)
        }
    }
}

/// Evaluates whether network access should be blocked at `now` according to `config`.
pub fn evaluate_network_schedule(
    config: &NetworkScheduleConfig,
    now: DateTime<Local>,
) -> NetworkScheduleEvaluation {
    if !config.enabled {
        return NetworkScheduleEvaluation {
            should_block: false,
            should_block_dns: false,
            in_active_window: false,
            override_active: false,
            matched_window: None,
        };
    }

    let active_today_override = config
        .today_override
        .as_ref()
        .filter(|o| o.is_active_for(now));

    if active_today_override
        .map(|o| o.disable_bedtime_today)
        .unwrap_or(false)
    {
        return NetworkScheduleEvaluation {
            should_block: false,
            should_block_dns: false,
            in_active_window: false,
            override_active: true,
            matched_window: None,
        };
    }

    let start_delay_minutes = if config.mode == NetworkScheduleMode::BlockOnlyInWindows {
        active_today_override
            .map(|o| o.bedtime_extension_minutes.min(360))
            .unwrap_or(0)
    } else {
        0
    };

    let matched = config
        .windows
        .iter()
        .find(|w| window_matches_local_time(w, now, start_delay_minutes))
        .cloned();

    let in_active_window = matched.is_some();

    if let Some(until_ts) = config.override_allow_until {
        if now.timestamp() < until_ts {
            return NetworkScheduleEvaluation {
                should_block: false,
                should_block_dns: false,
                in_active_window,
                override_active: true,
                matched_window: matched,
            };
        }
    }

    let should_block = match config.mode {
        NetworkScheduleMode::AllowOnlyInWindows => !in_active_window,
        NetworkScheduleMode::BlockOnlyInWindows => in_active_window,
    };

    NetworkScheduleEvaluation {
        should_block,
        should_block_dns: should_block && config.block_dns,
        in_active_window,
        override_active: false,
        matched_window: matched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn local_dt(year: i32, month: u32, day: u32, hour: u32, min: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, hour, min, 0)
            .single()
            .expect("valid local datetime")
    }

    #[test]
    fn test_disabled_schedule_never_blocks() {
        let cfg = NetworkScheduleConfig {
            enabled: false,
            mode: NetworkScheduleMode::AllowOnlyInWindows,
            windows: vec![],
            ..Default::default()
        };
        let eval = evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 10, 0));
        assert!(!eval.should_block);
        assert!(!eval.should_block_dns);
        assert!(!eval.in_active_window);
    }

    #[test]
    fn test_block_only_in_windows_mode() {
        // 2026-12-14 is Monday
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "w1".into(),
                label: Some("Giờ học".into()),
                days: vec![DayOfWeek::Mon, DayOfWeek::Wed],
                start: "19:00".into(),
                end: "21:00".into(),
                enabled: true,
            }],
            ..Default::default()
        };

        // Monday 19:30 -> inside window -> blocked + DNS blocked
        let eval_in = evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 19, 30));
        assert!(eval_in.should_block);
        assert!(eval_in.should_block_dns);
        assert!(eval_in.in_active_window);

        // Monday 21:00 -> end boundary exclusive -> allowed
        let eval_end = evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 21, 0));
        assert!(!eval_end.should_block);

        // Tuesday 19:30 -> wrong day -> allowed
        let eval_tue = evaluate_network_schedule(&cfg, local_dt(2026, 12, 15, 19, 30));
        assert!(!eval_tue.should_block);
    }

    #[test]
    fn test_allow_only_in_windows_mode() {
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::AllowOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "w1".into(),
                label: Some("Giờ giải trí".into()),
                days: vec![DayOfWeek::Sat, DayOfWeek::Sun],
                start: "09:00".into(),
                end: "11:00".into(),
                enabled: true,
            }],
            ..Default::default()
        };

        // Monday 10:00 -> outside window -> blocked
        let eval_mon = evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 10, 0));
        assert!(eval_mon.should_block);
        assert!(!eval_mon.in_active_window);

        // Saturday 2026-12-19 09:30 -> inside window -> allowed
        let eval_sat = evaluate_network_schedule(&cfg, local_dt(2026, 12, 19, 9, 30));
        assert!(!eval_sat.should_block);
        assert!(eval_sat.in_active_window);
    }

    #[test]
    fn test_overnight_window_crossing_midnight() {
        // Friday 2026-12-18 22:00 to Saturday 06:00
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "night".into(),
                label: Some("Ngủ đêm".into()),
                days: vec![DayOfWeek::Fri],
                start: "22:00".into(),
                end: "06:00".into(),
                enabled: true,
            }],
            ..Default::default()
        };

        // Friday 21:59 -> not yet
        assert!(!evaluate_network_schedule(&cfg, local_dt(2026, 12, 18, 21, 59)).should_block);
        // Friday 22:00 -> blocked
        assert!(evaluate_network_schedule(&cfg, local_dt(2026, 12, 18, 22, 0)).should_block);
        // Saturday 05:59 -> still blocked from Friday's overnight window
        assert!(evaluate_network_schedule(&cfg, local_dt(2026, 12, 19, 5, 59)).should_block);
        // Saturday 06:00 -> unblocked
        assert!(!evaluate_network_schedule(&cfg, local_dt(2026, 12, 19, 6, 0)).should_block);
    }

    #[test]
    fn test_disabled_window_is_ignored() {
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "w1".into(),
                label: None,
                days: vec![DayOfWeek::Mon],
                start: "00:00".into(),
                end: "24:00".into(),
                enabled: false,
            }],
            ..Default::default()
        };
        assert!(!evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 12, 0)).should_block);
    }

    #[test]
    fn test_temporary_override_allows_until_expiry() {
        let now = local_dt(2026, 12, 14, 10, 0);
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::AllowOnlyInWindows,
            windows: vec![],
            block_dns: true,
            override_allow_until: Some(now.timestamp() + 900),
            ..Default::default()
        };

        // Before expiry: allowed + override_active = true
        let eval_before = evaluate_network_schedule(&cfg, now);
        assert!(!eval_before.should_block);
        assert!(!eval_before.should_block_dns);
        assert!(eval_before.override_active);

        // At/after expiry: blocked + override_active = false
        let expired_time = local_dt(2026, 12, 14, 10, 15);
        let eval_after = evaluate_network_schedule(&cfg, expired_time);
        assert!(eval_after.should_block);
        assert!(eval_after.should_block_dns);
        assert!(!eval_after.override_active);
    }

    #[test]
    fn test_validation() {
        let invalid_days = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "w1".into(),
                label: None,
                days: vec![],
                start: "08:00".into(),
                end: "09:00".into(),
                enabled: true,
            }],
            ..Default::default()
        };
        assert!(invalid_days.validate().is_err());

        let same_time = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "w1".into(),
                label: None,
                days: vec![DayOfWeek::Mon],
                start: "08:00".into(),
                end: "08:00".into(),
                enabled: true,
            }],
            ..Default::default()
        };
        assert!(same_time.validate().is_err());
    }

    #[test]
    fn test_today_override_disable_bedtime_and_expire_next_day() {
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "night".into(),
                label: Some("Giờ ngủ".into()),
                days: vec![DayOfWeek::Mon, DayOfWeek::Tue],
                start: "22:00".into(),
                end: "06:00".into(),
                enabled: true,
            }],
            today_override: Some(TodayOverride {
                date: "2026-12-14".into(),
                extra_quota_minutes: 45,
                bedtime_extension_minutes: 0,
                disable_bedtime_today: true,
            }),
            ..Default::default()
        };

        // On 2026-12-14 (Monday) at 22:30 -> bedtime disabled today
        let mon_night = local_dt(2026, 12, 14, 22, 30);
        let eval_mon = evaluate_network_schedule(&cfg, mon_night);
        assert!(!eval_mon.should_block);
        assert!(eval_mon.override_active);

        // Next day 2026-12-15 (Tuesday) at 22:30 -> override expired, blocked again
        let tue_night = local_dt(2026, 12, 15, 22, 30);
        let eval_tue = evaluate_network_schedule(&cfg, tue_night);
        assert!(eval_tue.should_block);
        assert!(!eval_tue.override_active);
    }

    #[test]
    fn test_today_override_bedtime_extension_and_extra_quota() {
        let today_ovr = TodayOverride {
            date: "2026-12-14".into(),
            extra_quota_minutes: 60,
            bedtime_extension_minutes: 60,
            disable_bedtime_today: false,
        };
        let cfg = NetworkScheduleConfig {
            enabled: true,
            mode: NetworkScheduleMode::BlockOnlyInWindows,
            windows: vec![NetworkScheduleWindow {
                id: "night".into(),
                label: None,
                days: vec![DayOfWeek::Mon],
                start: "22:00".into(),
                end: "06:00".into(),
                enabled: true,
            }],
            today_override: Some(today_ovr.clone()),
            ..Default::default()
        };

        // 22:30 on 2026-12-14: delayed by +60m to 23:00 -> allowed
        assert!(
            !evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 22, 30)).should_block
        );
        // 23:15 on 2026-12-14: past 23:00 -> blocked
        assert!(
            evaluate_network_schedule(&cfg, local_dt(2026, 12, 14, 23, 15)).should_block
        );
        // Extra quota active on 2026-12-14, 0 on 2026-12-15
        assert_eq!(
            today_ovr.effective_extra_quota_minutes(local_dt(2026, 12, 14, 15, 0)),
            60
        );
        assert_eq!(
            today_ovr.effective_extra_quota_minutes(local_dt(2026, 12, 15, 15, 0)),
            0
        );
    }
}
