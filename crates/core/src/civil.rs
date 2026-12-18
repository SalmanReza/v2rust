//! Calendar helpers. No external date library: the same integer arithmetic runs
//! on desktop Rust and on WebAssembly, in every time zone.

use serde::{Deserialize, Serialize};

pub const DAY_MS: i64 = 86_400_000;
pub const MINUTE_MS: i64 = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CivilDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl CivilDate {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        let days = days_from_civil(year, month as i32, day as i32);
        Self::from_days(days)
    }

    /// Days since 1970-01-01 for this civil date.
    pub fn days_since_epoch(&self) -> i64 {
        days_from_civil(self.year, self.month as i32, self.day as i32)
    }

    pub fn from_days(days: i64) -> Self {
        let (y, m, d) = civil_from_days(days);
        Self {
            year: y,
            month: m as u32,
            day: d as u32,
        }
    }

    pub fn add_days(&self, n: i64) -> Self {
        Self::from_days(self.days_since_epoch() + n)
    }

    /// Monday = 0, ..., Sunday = 6.
    pub fn weekday_mon0(&self) -> u32 {
        (self.days_since_epoch() + 3).rem_euclid(7) as u32
    }

    /// Saturday = 0, ..., Friday = 6. The prayer week runs Saturday to Friday.
    pub fn weekday_sat0(&self) -> u32 {
        (self.weekday_mon0() + 2) % 7
    }

    /// Day of the civil year, 0-based.
    pub fn day_of_year(&self) -> u32 {
        (self.days_since_epoch() - days_from_civil(self.year, 1, 1)) as u32
    }

    /// Epoch milliseconds of local midnight for this civil date at the given
    /// offset from UTC (east positive, in minutes).
    pub fn local_midnight_ms(&self, tz_offset_minutes: i32) -> i64 {
        self.days_since_epoch() * DAY_MS - tz_offset_minutes as i64 * MINUTE_MS
    }

    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn parse_iso(value: &str) -> Option<Self> {
        let mut parts = value.split('-');
        let year = parts.next()?.parse::<i32>().ok()?;
        let month = parts.next()?.parse::<u32>().ok()?;
        let day = parts.next()?.parse::<u32>().ok()?;
        if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let date = Self::new(year, month, day);
        if date.year == year && date.month == month && date.day == day {
            Some(date)
        } else {
            None
        }
    }
}

/// Civil date and clock parts for an instant in a fixed UTC offset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDateTime {
    pub date: CivilDate,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

pub fn local_datetime(utc_ms: i64, tz_offset_minutes: i32) -> LocalDateTime {
    let local_ms = utc_ms + tz_offset_minutes as i64 * MINUTE_MS;
    let days = local_ms.div_euclid(DAY_MS);
    let of_day = local_ms.rem_euclid(DAY_MS);
    LocalDateTime {
        date: CivilDate::from_days(days),
        hour: (of_day / 3_600_000) as u32,
        minute: ((of_day / 60_000) % 60) as u32,
        second: ((of_day / 1000) % 60) as u32,
    }
}

/// Milliseconds of a local civil time interpreted at a fixed UTC offset.
pub fn local_ms(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32, tz_offset_minutes: i32) -> i64 {
    let days = days_from_civil(year, month as i32, day as i32);
    days * DAY_MS
        + hour as i64 * 3_600_000
        + minute as i64 * 60_000
        + second as i64 * 1000
        - tz_offset_minutes as i64 * MINUTE_MS
}

/// Howard Hinnant's proleptic Gregorian conversion.
pub fn days_from_civil(y: i32, m: i32, d: i32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400) as i64;
    let yoe = (y - era as i32 * 400) as i64;
    let mp = m + if m > 2 { -3 } else { 9 };
    let doy = (153 * mp as i64 + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i32, i32, i32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as i32, d as i32)
}
