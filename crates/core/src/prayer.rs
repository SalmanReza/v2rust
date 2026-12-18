//! Offline solar prayer-time engine. Rust port of the v5.7.1 calculation rules.
//!
//! Default profile: Karachi convention (Fajr 18°, Isha 18°), Hanafi Asr
//! (shadow factor 2), and Dhuhr starting six minutes after true solar noon.

use serde::{Deserialize, Serialize};

use crate::astronomy::{clamp, norm360, sun_position_low, DEG, RAD};
use crate::civil::{days_from_civil, CivilDate, DAY_MS, MINUTE_MS};

pub const ZAWAL_MARGIN_MINUTES: f64 = 6.0;

#[derive(Clone, Copy, Debug)]
pub struct MethodInfo {
    pub key: &'static str,
    pub en: &'static str,
    pub bn: &'static str,
    pub fajr: f64,
    pub isha: Option<f64>,
    pub isha_interval: Option<f64>,
    pub ramadan_isha_interval: Option<f64>,
    pub maghrib_angle: Option<f64>,
    pub shia: bool,
    pub adj_fajr: f64,
    pub adj_sunrise: f64,
    pub adj_dhuhr: f64,
    pub adj_asr: f64,
    pub adj_maghrib: f64,
    pub adj_isha: f64,
}

const fn m(key: &'static str, en: &'static str, bn: &'static str, fajr: f64, isha: Option<f64>) -> MethodInfo {
    MethodInfo {
        key, en, bn, fajr, isha, isha_interval: None, ramadan_isha_interval: None,
        maghrib_angle: None, shia: false,
        adj_fajr: 0.0, adj_sunrise: 0.0, adj_dhuhr: 0.0, adj_asr: 0.0, adj_maghrib: 0.0, adj_isha: 0.0,
    }
}

pub const METHODS: &[MethodInfo] = &[
    m("karachi", "University of Islamic Sciences, Karachi (18° / 18°)", "ইউনিভার্সিটি অব ইসলামিক সায়েন্সেস, করাচি (১৮° / ১৮°)", 18.0, Some(18.0)),
    m("mwl", "Muslim World League (18° / 17°)", "মুসলিম ওয়ার্ল্ড লীগ (১৮° / ১৭°)", 18.0, Some(17.0)),
    m("isna", "ISNA, North America (15° / 15°)", "ইসনা, উত্তর আমেরিকা (১৫° / ১৫°)", 15.0, Some(15.0)),
    m("egypt", "Egyptian General Authority of Survey (19.5° / 17.5°)", "মিশরীয় জেনারেল অথরিটি অব সার্ভে (১৯.৫° / ১৭.৫°)", 19.5, Some(17.5)),
    MethodInfo {
        key: "ummalqura", en: "Umm al-Qura, Makkah (18.5°, Isha 90 min; 120 in Ramadan)", bn: "উম্মুল কুরা, মক্কা (১৮.৫°, এশা ৯০ মিনিট; রমজানে ১২০)",
        fajr: 18.5, isha: None, isha_interval: Some(90.0), ramadan_isha_interval: Some(120.0),
        maghrib_angle: None, shia: false, adj_fajr: 0.0, adj_sunrise: 0.0, adj_dhuhr: 0.0, adj_asr: 0.0, adj_maghrib: 0.0, adj_isha: 0.0,
    },
    MethodInfo {
        key: "gulf", en: "Gulf Region (19.5°, Isha 90 min)", bn: "উপসাগরীয় অঞ্চল (১৯.৫°, এশা ৯০ মিনিট)",
        fajr: 19.5, isha: None, isha_interval: Some(90.0), ramadan_isha_interval: None,
        maghrib_angle: None, shia: false, adj_fajr: 0.0, adj_sunrise: 0.0, adj_dhuhr: 0.0, adj_asr: 0.0, adj_maghrib: 0.0, adj_isha: 0.0,
    },
    m("kuwait", "Kuwait (18° / 17.5°)", "কুয়েত (১৮° / ১৭.৫°)", 18.0, Some(17.5)),
    MethodInfo {
        key: "qatar", en: "Qatar (18°, Isha 90 min)", bn: "কাতার (১৮°, এশা ৯০ মিনিট)",
        fajr: 18.0, isha: None, isha_interval: Some(90.0), ramadan_isha_interval: None,
        maghrib_angle: None, shia: false, adj_fajr: 0.0, adj_sunrise: 0.0, adj_dhuhr: 0.0, adj_asr: 0.0, adj_maghrib: 0.0, adj_isha: 0.0,
    },
    m("singapore", "MUIS, Singapore (20° / 18°)", "মুইস, সিঙ্গাপুর (২০° / ১৮°)", 20.0, Some(18.0)),
    MethodInfo {
        key: "turkey", en: "Diyanet, Turkey (18° / 17°, with Diyanet offsets)", bn: "দিয়ানেত, তুরস্ক (১৮° / ১৭°, দিয়ানেতের সমন্বয়সহ)",
        fajr: 18.0, isha: Some(17.0), isha_interval: None, ramadan_isha_interval: None,
        maghrib_angle: None, shia: false, adj_fajr: 0.0, adj_sunrise: -7.0, adj_dhuhr: 5.0, adj_asr: 4.0, adj_maghrib: 7.0, adj_isha: 0.0,
    },
    MethodInfo {
        key: "tehran", en: "Institute of Geophysics, Tehran (17.7° / 14°, Maghrib 4.5°)", bn: "ইনস্টিটিউট অব জিওফিজিক্স, তেহরান (১৭.৭° / ১৪°, মাগরিব ৪.৫°)",
        fajr: 17.7, isha: Some(14.0), isha_interval: None, ramadan_isha_interval: None,
        maghrib_angle: Some(4.5), shia: true, adj_fajr: 0.0, adj_sunrise: 0.0, adj_dhuhr: 0.0, adj_asr: 0.0, adj_maghrib: 0.0, adj_isha: 0.0,
    },
    MethodInfo {
        key: "jafari", en: "Shia Ithna Ashari, Leva Institute, Qum (16° / 14°, Maghrib 4°)", bn: "শিয়া ইসনা আশারি, লেভা ইনস্টিটিউট, কোম (১৬° / ১৪°, মাগরিব ৪°)",
        fajr: 16.0, isha: Some(14.0), isha_interval: None, ramadan_isha_interval: None,
        maghrib_angle: Some(4.0), shia: true, adj_fajr: 0.0, adj_sunrise: 0.0, adj_dhuhr: 0.0, adj_asr: 0.0, adj_maghrib: 0.0, adj_isha: 0.0,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct SchoolInfo {
    pub key: &'static str,
    pub en: &'static str,
    pub bn: &'static str,
    pub asr_factor: f64,
}

pub const SCHOOLS: &[SchoolInfo] = &[
    SchoolInfo { key: "hanafi", en: "Hanafi (Asr shadow factor 2)", bn: "হানাফি (আসর ছায়া দ্বিগুণ)", asr_factor: 2.0 },
    SchoolInfo { key: "shafii", en: "Shafi‘i (Asr shadow factor 1)", bn: "শাফেয়ি (আসর ছায়া এক গুণ)", asr_factor: 1.0 },
    SchoolInfo { key: "maliki", en: "Maliki (Asr shadow factor 1)", bn: "মালেকি (আসর ছায়া এক গুণ)", asr_factor: 1.0 },
    SchoolInfo { key: "hanbali", en: "Hanbali (Asr shadow factor 1)", bn: "হাম্বলি (আসর ছায়া এক গুণ)", asr_factor: 1.0 },
    SchoolInfo { key: "jafari", en: "Ja‘fari (Asr shadow factor 1)", bn: "জাফরি (আসর ছায়া এক গুণ)", asr_factor: 1.0 },
];

pub const HIGH_LATITUDE_RULES: &[(&str, &str, &str)] = &[
    ("none", "None (pure angles)", "নেই (শুধু কোণ)"),
    ("middle", "Middle of the night", "রাতের মধ্যভাগ"),
    ("seventh", "One-seventh of the night", "রাতের এক-সপ্তমাংশ"),
    ("angle", "Angle-based", "কোণভিত্তিক"),
];

pub fn method(key: &str) -> &'static MethodInfo {
    METHODS.iter().find(|item| item.key == key).unwrap_or(&METHODS[0])
}

pub fn school(key: &str) -> &'static SchoolInfo {
    SCHOOLS.iter().find(|item| item.key == key).unwrap_or(&SCHOOLS[0])
}

pub fn sanitize_profile(method_key: &str, school_key: &str, high_latitude: &str) -> (String, String, String) {
    let m = method(method_key).key.to_string();
    let s = school(school_key).key.to_string();
    let h = if HIGH_LATITUDE_RULES.iter().any(|(k, _, _)| *k == high_latitude) { high_latitude } else { "none" };
    (m, s, h.to_string())
}

pub fn preset_for_school(school_key: &str, current_method: &str) -> &'static str {
    let current = method(current_method);
    if school_key == "jafari" {
        if current.shia { current.key } else { "jafari" }
    } else if current.shia {
        if school_key == "hanafi" { "karachi" } else { "mwl" }
    } else {
        current.key
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrayerOptions {
    pub method: String,
    pub school: String,
    pub high_latitude: String,
    /// True when the coming night belongs to Ramadan (for Umm al-Qura Isha +120).
    pub ramadan: bool,
    /// User minute adjustments applied last: [fajr, sunrise, dhuhr, asr, maghrib, isha].
    pub adjustments: [f64; 6],
}

impl Default for PrayerOptions {
    fn default() -> Self {
        Self {
            method: "karachi".into(),
            school: "hanafi".into(),
            high_latitude: "none".into(),
            ramadan: false,
            adjustments: [0.0; 6],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrayerTimes {
    pub fajr: i64,
    pub sunrise: i64,
    pub solar_noon: i64,
    pub zawal_start: i64,
    pub zawal_end: i64,
    pub dhuhr: i64,
    pub asr: i64,
    pub sunset: i64,
    pub maghrib: i64,
    pub isha: i64,
}

fn hour_angle(angle: f64, latitude: f64, declination: f64) -> f64 {
    let numerator = (angle * RAD).sin() - (latitude * RAD).sin() * declination.sin();
    let denominator = (latitude * RAD).cos() * declination.cos();
    let ratio = numerator / denominator;
    (clamp(ratio, -1.0, 1.0)).acos()
}

fn hour_angle_or_null(angle: f64, latitude: f64, declination: f64) -> Option<f64> {
    let numerator = (angle * RAD).sin() - (latitude * RAD).sin() * declination.sin();
    let denominator = (latitude * RAD).cos() * declination.cos();
    let ratio = numerator / denominator;
    if ratio.abs() <= 1.0 { Some(ratio.acos()) } else { None }
}

fn asr_angle(factor: f64, latitude: f64, declination: f64) -> f64 {
    (1.0 / (factor + (latitude * RAD - declination).abs().tan())).atan() * DEG
}

fn add_minutes(ms: i64, minutes: f64) -> i64 {
    ms + (minutes * MINUTE_MS as f64).round() as i64
}

/// Calculate prayer times for a local civil date and device UTC offset.
pub fn calculate_prayer_times(
    date: CivilDate,
    latitude: f64,
    longitude: f64,
    tz_offset_minutes: i32,
    options: &PrayerOptions,
) -> Result<PrayerTimes, String> {
    if !latitude.is_finite() || !longitude.is_finite() || latitude.abs() > 90.0 || longitude.abs() > 180.0 {
        return Err("Invalid coordinates".into());
    }
    if tz_offset_minutes.abs() > 14 * 60 {
        return Err("Invalid time-zone offset".into());
    }
    let (method_key, school_key, high_lat) = sanitize_profile(&options.method, &options.school, &options.high_latitude);
    let method = method(&method_key);
    let asr_factor = school(&school_key).asr_factor;

    let offset_hours = tz_offset_minutes as f64 / 60.0;
    let day0 = date.days_since_epoch();
    let local_midnight = date.local_midnight_ms(tz_offset_minutes);
    let local_date_at = |decimal_hour: f64| -> i64 {
        local_midnight + (decimal_hour * 3_600_000.0).round() as i64
    };

    // Same construction as the original: evaluate the solar series at 12:00 UTC
    // on the civil date shifted by the device offset.
    let solar_for = |day_offset: i64| -> (f64, f64, f64) {
        let noon_utc = (day0 + day_offset) * DAY_MS + 12 * 3_600_000
            - (offset_hours * 3_600_000.0).round() as i64;
        let jd = noon_utc as f64 / 86_400_000.0 + 2_440_587.5;
        let (declination, equation_of_time) = sun_position_low(jd);
        let noon_hour = 12.0 + offset_hours - longitude / 15.0 - equation_of_time + day_offset as f64 * 24.0;
        (declination, equation_of_time, noon_hour)
    };

    let (declination, _eot, solar_noon_hour) = solar_for(0);
    let angle_hours = |angle: f64| hour_angle(angle, latitude, declination) * DEG / 15.0;
    let exact_hours = |angle: f64| hour_angle_or_null(angle, latitude, declination).map(|h| h * DEG / 15.0);

    let solar_noon = local_date_at(solar_noon_hour);
    let sunrise = local_date_at(solar_noon_hour - angle_hours(-0.833));
    let sunset = local_date_at(solar_noon_hour + angle_hours(-0.833));
    let mut fajr = local_date_at(solar_noon_hour - angle_hours(-method.fajr));
    let asr_angle_value = asr_angle(asr_factor, latitude, declination);
    let asr = local_date_at(solar_noon_hour + hour_angle(asr_angle_value, latitude, declination) * DEG / 15.0);
    let maghrib = match method.maghrib_angle {
        Some(angle) => local_date_at(solar_noon_hour + angle_hours(-angle)),
        None => sunset,
    };
    let interval = match (method.isha_interval, method.ramadan_isha_interval) {
        (Some(_), Some(ramadan)) if options.ramadan => ramadan,
        (Some(base), _) => base,
        _ => 0.0,
    };
    let mut isha = if interval > 0.0 {
        add_minutes(sunset, interval)
    } else {
        local_date_at(solar_noon_hour + angle_hours(-method.isha.unwrap_or(18.0)))
    };

    // Optional high-latitude safeguards (night = sunset to next sunrise).
    if high_lat != "none" {
        let (next_dec, _next_eot, next_noon_hour) = solar_for(1);
        let next_rise_hours = hour_angle(-0.833, latitude, next_dec) * DEG / 15.0;
        let next_sunrise = local_date_at(next_noon_hour - next_rise_hours);
        let night = (next_sunrise - sunset) as f64;
        let portion = |angle: f64| -> f64 {
            match high_lat.as_str() {
                "middle" => 1.0 / 2.0,
                "seventh" => 1.0 / 7.0,
                _ => angle / 60.0,
            }
        };
        let safe_fajr = sunrise - (portion(method.fajr) * night).round() as i64;
        if exact_hours(-method.fajr).is_none() || fajr < safe_fajr {
            fajr = safe_fajr;
        }
        if interval <= 0.0 {
            let isha_angle = method.isha.unwrap_or(18.0);
            let safe_isha = sunset + (portion(isha_angle) * night).round() as i64;
            if exact_hours(-isha_angle).is_none() || isha > safe_isha {
                isha = safe_isha;
            }
        }
    }

    if isha <= maghrib {
        isha = add_minutes(maghrib, 1.0);
    }
    let zawal_start = add_minutes(solar_noon, -ZAWAL_MARGIN_MINUTES);
    let dhuhr = add_minutes(solar_noon, ZAWAL_MARGIN_MINUTES.max(method.adj_dhuhr));

    Ok(PrayerTimes {
        fajr: add_minutes(add_minutes(fajr, method.adj_fajr), options.adjustments[0]),
        sunrise: add_minutes(add_minutes(sunrise, method.adj_sunrise), options.adjustments[1]),
        solar_noon,
        zawal_start: add_minutes(zawal_start, 0.0),
        zawal_end: add_minutes(solar_noon, ZAWAL_MARGIN_MINUTES),
        dhuhr: add_minutes(add_minutes(dhuhr, 0.0), options.adjustments[2]),
        asr: add_minutes(add_minutes(asr, method.adj_asr), options.adjustments[3]),
        sunset,
        maghrib: add_minutes(add_minutes(maghrib, method.adj_maghrib), options.adjustments[4]),
        isha: add_minutes(add_minutes(isha, method.adj_isha), options.adjustments[5]),
    })
}

/// Ja'fari midnight (end of Isha): halfway between sunset and the next Fajr.
pub fn jafari_midnight(
    date: CivilDate,
    latitude: f64,
    longitude: f64,
    tz_offset_minutes: i32,
    options: &PrayerOptions,
) -> Result<i64, String> {
    let today = calculate_prayer_times(date, latitude, longitude, tz_offset_minutes, options)?;
    let next = calculate_prayer_times(date.add_days(1), latitude, longitude, tz_offset_minutes, options)?;
    Ok(today.sunset + (next.fajr - today.sunset) / 2)
}

/// Prohibited intervals: sunrise + 20 min, Zawal, and the last 15 min before sunset.
pub fn prohibited_intervals(times: &PrayerTimes) -> [(&'static str, i64, i64); 3] {
    [
        ("sunrise", times.sunrise, times.sunrise + 20 * MINUTE_MS),
        ("zawal", times.zawal_start, times.zawal_end),
        ("sunset", times.sunset - 15 * MINUTE_MS, times.sunset),
    ]
}

/// The six required prayers in timetable order. Dhuhr is labelled Dhuhr/Jumu'ah
/// on Friday by the interface.
pub const OBLIGATORY: [&str; 5] = ["fajr", "dhuhr", "asr", "maghrib", "isha"];
pub const TIMETABLE: [&str; 6] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];

pub fn time_of(times: &PrayerTimes, key: &str) -> Option<i64> {
    match key {
        "fajr" => Some(times.fajr),
        "sunrise" => Some(times.sunrise),
        "dhuhr" => Some(times.dhuhr),
        "asr" => Some(times.asr),
        "maghrib" => Some(times.maghrib),
        "isha" => Some(times.isha),
        "zawal_start" => Some(times.zawal_start),
        _ => None,
    }
}

/// Ensure dates built from JS-like years are normalised.
pub fn ymd(year: i32, month: u32, day: u32) -> CivilDate {
    CivilDate::from_days(days_from_civil(year, month as i32, day as i32))
}

pub fn norm_deg(value: f64) -> f64 {
    norm360(value)
}
