// SPDX-License-Identifier: MIT OR Apache-2.0
//! Times and dates as the person asked for them in Preferences. Kept for the whole app, like the
//! language, so every screen writes them the same way.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use agora_protocol::Timestamp;
use chrono::{DateTime, Local, TimeZone as _};

use crate::settings::DateFormat;

static TWELVE_HOURS: AtomicBool = AtomicBool::new(false);
static DATE: AtomicU8 = AtomicU8::new(0);

pub fn set(twelve_hours: bool, date: DateFormat) {
    TWELVE_HOURS.store(twelve_hours, Ordering::Relaxed);
    DATE.store(date as u8, Ordering::Relaxed);
}

/// The time of day at `at`, here.
pub fn clock(at: Timestamp) -> String {
    local(at).map_or_else(String::new, |t| {
        t.format(clock_pattern(TWELVE_HOURS.load(Ordering::Relaxed)))
            .to_string()
    })
}

/// The day `at` falls on, here.
pub fn date(at: Timestamp) -> String {
    let format = match DATE.load(Ordering::Relaxed) {
        1 => DateFormat::MonthFirst,
        2 => DateFormat::Iso,
        _ => DateFormat::DayFirst,
    };
    local(at).map_or_else(String::new, |t| t.format(date_pattern(format)).to_string())
}

fn clock_pattern(twelve_hours: bool) -> &'static str {
    if twelve_hours {
        "%-I:%M %p"
    } else {
        "%H:%M"
    }
}

fn date_pattern(format: DateFormat) -> &'static str {
    match format {
        DateFormat::DayFirst => "%d/%m/%Y",
        DateFormat::MonthFirst => "%m/%d/%Y",
        DateFormat::Iso => "%Y-%m-%d",
    }
}

fn local(at: Timestamp) -> Option<DateTime<Local>> {
    Local.timestamp_millis_opt(at).single()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn each_format_writes_the_same_moment_its_own_way() {
        let t = chrono::NaiveDate::from_ymd_opt(2026, 12, 21)
            .unwrap()
            .and_hms_opt(15, 5, 0)
            .unwrap();
        let time = |twelve| t.format(clock_pattern(twelve)).to_string();
        assert_eq!(
            (time(false), time(true)),
            ("15:05".into(), "3:05 PM".into())
        );
        let day = |f| t.format(date_pattern(f)).to_string();
        assert_eq!(day(DateFormat::DayFirst), "21/12/2026");
        assert_eq!(day(DateFormat::MonthFirst), "12/21/2026");
        assert_eq!(day(DateFormat::Iso), "2026-12-21");
    }
}
