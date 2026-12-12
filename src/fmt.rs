//! Short text for times and dates, shared by the app, reminders and the CLI.

use chrono::{NaiveDate, NaiveTime, Timelike};

/// "Dec 8" / "8 Dec" (`day_first`).
pub fn month_day(d: NaiveDate, day_first: bool) -> String {
    d.format(if day_first { "%-d %b" } else { "%b %-d" }).to_string()
}

/// "Tue Dec 8" / "Tue 8 Dec".
pub fn weekday_day(d: NaiveDate, day_first: bool) -> String {
    format!("{} {}", d.format("%a"), month_day(d, day_first))
}

/// "Dec 8, 2026" / "8 Dec 2026".
pub fn day_year(d: NaiveDate, day_first: bool) -> String {
    d.format(if day_first { "%-d %b %Y" } else { "%b %-d, %Y" }).to_string()
}

/// "9:30am" / "09:30".
pub fn time_label(t: NaiveTime, h24: bool) -> String {
    if h24 {
        return t.format("%H:%M").to_string();
    }
    let (pm, h) = t.hour12();
    let ampm = if pm { "pm" } else { "am" };
    if t.minute() == 0 { format!("{h}{ampm}") } else { format!("{h}:{:02}{ampm}", t.minute()) }
}

/// "in 25m", "in 2h 5m", "now".
pub fn countdown(mins: i64) -> String {
    match mins {
        m if m <= 0 => "now".into(),
        m if m < 60 => format!("in {m}m"),
        m if m < 1440 => {
            if m % 60 == 0 {
                format!("in {}h", m / 60)
            } else {
                format!("in {}h {}m", m / 60, m % 60)
            }
        }
        m => format!("in {}d", m / 1440),
    }
}
