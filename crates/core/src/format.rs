//! Time, date and Hijri formatting in English and Bangla.

use crate::civil::{local_datetime, CivilDate};
use crate::hijri::HijriDate;

pub const BN_DIGITS: [char; 10] = ['০', '১', '২', '৩', '৪', '৫', '৬', '৭', '৮', '৯'];

pub fn localize_digits(value: &str, bn: bool) -> String {
    if !bn {
        return value.to_string();
    }
    value
        .chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => BN_DIGITS[d as usize],
            None => c,
        })
        .collect()
}

pub fn pad2(n: u32) -> String {
    format!("{n:02}")
}

fn bangla_period(hour: u32) -> &'static str {
    match hour {
        4..=5 => "ভোর",
        6..=11 => "সকাল",
        12..=15 => "দুপুর",
        16..=17 => "বিকাল",
        18..=19 => "সন্ধ্যা",
        _ => "রাত",
    }
}

/// Format HH:MM (or 12-hour h:MM AM/PM) at a UTC offset.
pub fn format_hm(utc_ms: i64, tz_offset_minutes: i32, bn: bool, clock12: bool) -> String {
    let dt = local_datetime(utc_ms, tz_offset_minutes);
    if clock12 {
        let period_en = if dt.hour < 12 { "AM" } else { "PM" };
        let h24 = dt.hour % 12;
        let h = if h24 == 0 { 12 } else { h24 };
        if bn {
            format!("{} {}:{}", bangla_period(dt.hour), localize_digits(&h.to_string(), true), localize_digits(&pad2(dt.minute), true))
        } else {
            format!("{h}:{} {period_en}", pad2(dt.minute))
        }
    } else {
        let text = format!("{}:{}", pad2(dt.hour), pad2(dt.minute));
        localize_digits(&text, bn)
    }
}

/// Format HH:MM:SS at a UTC offset (24-hour clock, as used by the live clock).
pub fn format_hms(utc_ms: i64, tz_offset_minutes: i32, bn: bool) -> String {
    let dt = local_datetime(utc_ms, tz_offset_minutes);
    localize_digits(&format!("{}:{}:{}", pad2(dt.hour), pad2(dt.minute), pad2(dt.second)), bn)
}

pub fn format_duration(ms: i64, bn: bool) -> String {
    let total = (ms.max(0) / 1000) as i64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        let text = format!("{h}:{:02}:{:02}", m, s);
        localize_digits(&text, bn)
    } else {
        let text = format!("{m}:{:02}", s);
        localize_digits(&text, bn)
    }
}

const MONTHS_EN: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];
const MONTHS_BN: [&str; 12] = [
    "জানুয়ারি", "ফেব্রুয়ারি", "মার্চ", "এপ্রিল", "মে", "জুন", "জুলাই", "আগস্ট", "সেপ্টেম্বর", "অক্টোবর",
    "নভেম্বর", "ডিসেম্বর",
];
pub const WEEKDAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const WEEKDAYS_BN: [&str; 7] = ["সোমবার", "মঙ্গলবার", "বুধবার", "বৃহস্পতিবার", "শুক্রবার", "শনিবার", "রবিবার"];

pub fn format_gregorian(date: CivilDate, bn: bool) -> String {
    let wd = date.weekday_mon0() as usize;
    let m = (date.month as usize).saturating_sub(1).min(11);
    if bn {
        format!(
            "{}, {} {} {}",
            WEEKDAYS_BN[wd],
            localize_digits(&date.day.to_string(), true),
            MONTHS_BN[m],
            localize_digits(&date.year.to_string(), true)
        )
    } else {
        format!("{}, {} {} {}", WEEKDAYS_EN[wd], date.day, MONTHS_EN[m], date.year)
    }
}

pub const HIJRI_MONTHS_EN: [&str; 12] = [
    "Muharram", "Safar", "Rabi al-Awwal", "Rabi al-Thani", "Jumada al-Ula", "Jumada al-Akhirah", "Rajab",
    "Sha'ban", "Ramadan", "Shawwal", "Dhul Qi'dah", "Dhul Hijjah",
];
pub const HIJRI_MONTHS_BN: [&str; 12] = [
    "মুহাররম", "সফর", "রবিউল আউয়াল", "রবিউস সানি", "জমাদিউল আউয়াল", "জমাদিউস সানি", "রজব", "শাবান",
    "রমজান", "শাওয়াল", "জিলকদ", "জিলহজ",
];

pub fn format_hijri(h: &HijriDate, bn: bool) -> String {
    let m = (h.month as usize).saturating_sub(1).min(11);
    if bn {
        format!(
            "{} {} {}, হিজরি",
            localize_digits(&h.day.to_string(), true),
            HIJRI_MONTHS_BN[m],
            localize_digits(&h.year.to_string(), true)
        )
    } else {
        format!("{} {} {} AH", h.day, HIJRI_MONTHS_EN[m], h.year)
    }
}

pub fn clock_period_12h(hour: u32, bn: bool) -> &'static str {
    if bn {
        bangla_period(hour)
    } else if hour < 12 {
        "AM"
    } else {
        "PM"
    }
}
