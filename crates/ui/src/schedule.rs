//! Turns prayer times and the Hijri date into the day's trackable rows, parts,
//! voluntary windows and progress-ring segments.

use std::collections::HashMap;

use prayer_core::civil::{CivilDate, MINUTE_MS};
use prayer_core::hijri::HijriDate;
use prayer_core::prayer::{calculate_prayer_times, method, PrayerOptions, PrayerTimes};
use prayer_core::format::localize_digits;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Fard,
    Sunnah,
    Nafl,
    Voluntary,
    Seasonal,
}

impl Layer {
    pub fn color(self) -> &'static str {
        match self {
            Layer::Fard => "var(--fard)",
            Layer::Sunnah => "var(--sunnah)",
            Layer::Nafl => "var(--nafl)",
            Layer::Voluntary => "var(--vol)",
            Layer::Seasonal => "var(--seasonal)",
        }
    }
    pub fn sound(self) -> &'static str {
        match self {
            Layer::Fard => "fard",
            Layer::Sunnah => "sunnah",
            Layer::Nafl => "nafl",
            Layer::Voluntary => "voluntary",
            Layer::Seasonal => "seasonal",
        }
    }
    pub fn name(self, bn: bool) -> &'static str {
        match (self, bn) {
            (Layer::Fard, false) => "Fard", (Layer::Fard, true) => "ফরজ",
            (Layer::Sunnah, false) => "Sunnah", (Layer::Sunnah, true) => "সুন্নাত",
            (Layer::Nafl, false) => "Nafl", (Layer::Nafl, true) => "নফল",
            (Layer::Voluntary, false) => "Voluntary", (Layer::Voluntary, true) => "স্বেচ্ছা",
            (Layer::Seasonal, false) => "Seasonal", (Layer::Seasonal, true) => "মৌসুমি",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Part {
    pub id: String,
    pub layer: Layer,
    pub label_en: String,
    pub label_bn: String,
}

#[derive(Clone, Debug)]
pub struct TrackRow {
    pub key: String,
    pub name_en: String,
    pub name_bn: String,
    pub guidance_key: String,
    pub start: i64,
    pub end: i64,
    pub parts: Vec<Part>,
    pub voluntary: bool,
    pub seasonal: bool,
}

#[derive(Clone, Debug)]
pub struct DaySchedule {
    pub date: CivilDate,
    pub times: PrayerTimes,
    pub next_fajr: i64,
    pub rows: Vec<TrackRow>,
    pub voluntary: Vec<TrackRow>,
    pub friday: bool,
    pub jafari_midnight: Option<i64>,
}

fn part(id: &str, layer: Layer, en: &str, bn: &str) -> Part {
    Part { id: id.to_string(), layer, label_en: en.to_string(), label_bn: bn.to_string() }
}

pub fn build_schedule(
    date: CivilDate,
    latitude: f64,
    longitude: f64,
    tz_offset: i32,
    options: &PrayerOptions,
    hijri: Option<&HijriDate>,
) -> Result<DaySchedule, String> {
    let times = calculate_prayer_times(date, latitude, longitude, tz_offset, options)?;
    let next_options = PrayerOptions { ramadan: false, ..options.clone() };
    let next_times = calculate_prayer_times(date.add_days(1), latitude, longitude, tz_offset, &next_options)?;
    let next_fajr = next_times.fajr;
    let friday = date.weekday_mon0() == 4;
    let tomorrow_hijri = hijri.map(|h| h.day == 30 || h.month == 12 && h.day == 30);
    let _ = tomorrow_hijri;
    let shia = prayer_core::prayer::method(&options.method).shia || options.school == "jafari";

    let dhuhr_key = if friday { "jumuah" } else { "dhuhr" };
    let dhuhr_fard_label = if friday {
        ("Jumu'ah · 2 Fard", "জুমা · ২ ফরজ")
    } else {
        ("4 Fard", "৪ ফরজ")
    };
    let rows = vec![
        TrackRow {
            key: "fajr".into(), name_en: "Fajr".into(), name_bn: "ফজর".into(), guidance_key: "fajr".into(),
            start: times.fajr, end: times.sunrise, voluntary: false, seasonal: false,
            parts: vec![
                part("fajr:sunnah", Layer::Sunnah, "2 Sunnah before", "২ সুন্নাত (আগে)"),
                part("fajr:fard", Layer::Fard, "2 Fard", "২ ফরজ"),
            ],
        },
        TrackRow {
            key: dhuhr_key.into(),
            name_en: if friday { "Dhuhr / Jumu'ah".into() } else { "Dhuhr".into() },
            name_bn: if friday { "যোহর / জুমা".into() } else { "যোহর".into() },
            guidance_key: dhuhr_key.into(),
            start: times.dhuhr, end: times.asr, voluntary: false, seasonal: false,
            parts: vec![
                part("dhuhr:sunnah_before", Layer::Sunnah, "4 Sunnah before", "৪ সুন্নাত (আগে)"),
                part("dhuhr:fard", Layer::Fard, dhuhr_fard_label.0, dhuhr_fard_label.1),
                part("dhuhr:sunnah_after", Layer::Sunnah, "2 Sunnah after", "২ সুন্নাত (পরে)"),
                part("dhuhr:nafl", Layer::Nafl, "2 Nafl", "২ নফল"),
            ],
        },
        TrackRow {
            key: "asr".into(), name_en: "Asr".into(), name_bn: "আসর".into(), guidance_key: "asr".into(),
            start: times.asr, end: times.maghrib, voluntary: false, seasonal: false,
            parts: vec![
                part("asr:sunnah", Layer::Sunnah, "4 Sunnah (ghayr mu'akkadah)", "৪ সুন্নাত (গায়রে মুয়াক্কাদা)"),
                part("asr:fard", Layer::Fard, "4 Fard", "৪ ফরজ"),
            ],
        },
        TrackRow {
            key: "maghrib".into(), name_en: "Maghrib".into(), name_bn: "মাগরিব".into(), guidance_key: "maghrib".into(),
            start: times.maghrib, end: times.isha, voluntary: false, seasonal: false,
            parts: vec![
                part("maghrib:fard", Layer::Fard, "3 Fard", "৩ ফরজ"),
                part("maghrib:sunnah", Layer::Sunnah, "2 Sunnah after", "২ সুন্নাত (পরে)"),
                part("maghrib:nafl", Layer::Nafl, "2 Nafl", "২ নফল"),
            ],
        },
        TrackRow {
            key: "isha".into(), name_en: "Isha".into(), name_bn: "ইশা".into(), guidance_key: "isha".into(),
            start: times.isha, end: next_fajr, voluntary: false, seasonal: false,
            parts: vec![
                part("isha:sunnah_before", Layer::Sunnah, "4 Sunnah before", "৪ সুন্নাত (আগে)"),
                part("isha:fard", Layer::Fard, "4 Fard", "৪ ফরজ"),
                part("isha:sunnah_after", Layer::Sunnah, "2 Sunnah after", "২ সুন্নাত (পরে)"),
                part("isha:nafl", Layer::Nafl, "2 Nafl", "২ নফল"),
            ],
        },
    ];

    let last_third = times.sunset + ((next_fajr - times.sunset) as f64 * 2.0 / 3.0) as i64;
    let mut voluntary = vec![
        TrackRow {
            key: "duha".into(), name_en: "Duha".into(), name_bn: "দুহা".into(), guidance_key: "duha".into(),
            start: times.sunrise + 20 * MINUTE_MS, end: times.zawal_start, voluntary: true, seasonal: false,
            parts: vec![part("duha", Layer::Voluntary, "2–12 rak'ahs", "২–১২ রাকাত")],
        },
        TrackRow {
            key: "awwabin".into(), name_en: "Awwabin".into(), name_bn: "আওয়াবিন".into(), guidance_key: "awwabin".into(),
            start: times.maghrib, end: times.isha, voluntary: true, seasonal: false,
            parts: vec![part("awwabin", Layer::Voluntary, "6 rak'ahs", "৬ রাকাত")],
        },
        TrackRow {
            key: "tahajjud".into(), name_en: "Tahajjud".into(), name_bn: "তাহাজ্জুদ".into(), guidance_key: "tahajjud".into(),
            start: last_third, end: next_fajr, voluntary: true, seasonal: false,
            parts: vec![part("tahajjud", Layer::Voluntary, "2–8 rak'ahs", "২–৮ রাকাত")],
        },
        TrackRow {
            key: "witr".into(), name_en: "Witr".into(), name_bn: "বিতর".into(), guidance_key: "witr".into(),
            start: times.isha, end: next_fajr, voluntary: true, seasonal: false,
            parts: vec![part("witr", Layer::Voluntary, "1 or 3 rak'ahs", "১ বা ৩ রাকাত")],
        },
    ];
    if let Some(h) = hijri {
        if h.month == 9 && !shia {
            voluntary.push(TrackRow {
                key: "tarawih".into(), name_en: "Tarawih".into(), name_bn: "তারাবিহ".into(), guidance_key: "tarawih".into(),
                start: times.isha, end: next_fajr, voluntary: true, seasonal: true,
                parts: vec![part("tarawih", Layer::Seasonal, "20 rak'ahs (commonly)", "২০ রাকাত (প্রচলিত)")],
            });
        }
        if (h.month == 10 && h.day == 1) || (h.month == 12 && h.day == 10) {
            voluntary.push(TrackRow {
                key: "eid_prayer".into(), name_en: "Eid prayer".into(), name_bn: "ঈদের নামাজ".into(), guidance_key: "eid_prayer".into(),
                start: times.sunrise + 20 * MINUTE_MS, end: times.zawal_start, voluntary: true, seasonal: true,
                parts: vec![part("eid_prayer", Layer::Seasonal, "2 rak'ahs with khutbah", "খুতবাসহ ২ রাকাত")],
            });
        }
    }

    let jafari_midnight = if method(&options.method).shia {
        Some(times.sunset + (next_fajr - times.sunset) / 2)
    } else {
        None
    };

    Ok(DaySchedule { date, times, next_fajr, rows, voluntary, friday, jafari_midnight })
}

pub fn is_done(history: &HashMap<String, Vec<String>>, date: &CivilDate, id: &str) -> bool {
    history.get(&date.iso()).map(|list| list.iter().any(|x| x == id)).unwrap_or(false)
}

#[derive(Clone, Debug)]
pub struct RingLayer {
    pub layer: Layer,
    pub items: Vec<(String, bool)>,
}

/// Concentric ring layers for one day, in prayer-time order.
pub fn ring_layers(schedule: &DaySchedule, history: &HashMap<String, Vec<String>>) -> Vec<RingLayer> {
    let date = schedule.date;
    let collect = |wanted: Layer| -> Vec<(String, bool)> {
        schedule
            .rows
            .iter()
            .flat_map(|row| row.parts.iter())
            .filter(|p| p.layer == wanted)
            .map(|p| (p.id.clone(), is_done(history, &date, &p.id)))
            .collect()
    };
    let mut layers = vec![
        RingLayer { layer: Layer::Fard, items: collect(Layer::Fard) },
        RingLayer { layer: Layer::Sunnah, items: collect(Layer::Sunnah) },
        RingLayer { layer: Layer::Nafl, items: collect(Layer::Nafl) },
        RingLayer {
            layer: Layer::Voluntary,
            items: schedule.voluntary.iter().filter(|r| !r.seasonal).map(|r| (r.key.clone(), is_done(history, &date, &r.key))).collect(),
        },
    ];
    let seasonal: Vec<(String, bool)> = schedule
        .voluntary
        .iter()
        .filter(|r| r.seasonal)
        .map(|r| (r.key.clone(), is_done(history, &date, &r.key)))
        .collect();
    if !seasonal.is_empty() {
        layers.push(RingLayer { layer: Layer::Seasonal, items: seasonal });
    }
    layers
}

pub fn all_done(layers: &[RingLayer]) -> bool {
    layers.iter().all(|l| l.items.iter().all(|(_, done)| *done))
}

pub fn fard_done(layers: &[RingLayer]) -> (usize, usize) {
    layers.first().map(|l| (l.items.iter().filter(|(_, d)| *d).count(), l.items.len())).unwrap_or((0, 5))
}

/// Weekly progress: seven civil days from Saturday to Friday. Each day keeps
/// five Fard cells and separate counts for the other layers.
#[derive(Clone, Debug)]
pub struct WeekDay {
    pub date: CivilDate,
    pub fard: Vec<bool>,
    pub nafl_done: usize,
    pub nafl_total: usize,
    pub sunnah_done: usize,
    pub sunnah_total: usize,
    pub vol_done: usize,
    pub vol_total: usize,
}

pub fn week_start(date: CivilDate) -> CivilDate {
    date.add_days(-(date.weekday_sat0() as i64))
}

pub fn week_stats(
    date: CivilDate,
    latitude: f64,
    longitude: f64,
    tz_offset_for: &dyn Fn(CivilDate) -> i32,
    options: &PrayerOptions,
    history: &HashMap<String, Vec<String>>,
) -> Vec<WeekDay> {
    let start = week_start(date);
    let mut days = Vec::with_capacity(7);
    for offset in 0..7 {
        let d = start.add_days(offset);
        let tz = tz_offset_for(d);
        let sched = match build_schedule(d, latitude, longitude, tz, options, None) {
            Ok(s) => s,
            Err(_) => {
                days.push(WeekDay { date: d, fard: vec![false; 5], nafl_done: 0, nafl_total: 0, sunnah_done: 0, sunnah_total: 0, vol_done: 0, vol_total: 0 });
                continue;
            }
        };
        let layers = ring_layers(&sched, history);
        let fard: Vec<bool> = layers.first().map(|l| l.items.iter().map(|(_, d)| *d).collect()).unwrap_or_else(|| vec![false; 5]);
        let count = |idx: usize| -> (usize, usize) {
            layers.get(idx).map(|l| (l.items.iter().filter(|(_, d)| *d).count(), l.items.len())).unwrap_or((0, 0))
        };
        let (sunnah_done, sunnah_total) = count(1);
        let (nafl_done, nafl_total) = count(2);
        let (vol_done, vol_total) = count(3);
        days.push(WeekDay { date: d, fard, nafl_done, nafl_total, sunnah_done, sunnah_total, vol_done, vol_total });
    }
    days
}

/// Day-aware status line: occasion -> weekday -> progress -> reflection.
pub fn day_status(
    schedule: &DaySchedule,
    hijri: Option<&HijriDate>,
    layers: &[RingLayer],
    bn: bool,
    tz_offset: i32,
    now_ms: i64,
    reflection: &str,
    shia: bool,
) -> String {
    if let Some(h) = hijri {
        if !shia {
            if h.month == 10 && h.day == 1 { return if bn { "ঈদুল ফিতর মোবারক".into() } else { "Eid al-Fitr Mubarak".into() }; }
            if h.month == 12 && h.day == 10 { return if bn { "ঈদুল আযহা মোবারক".into() } else { "Eid al-Adha Mubarak".into() }; }
            if h.month == 12 && (1..=9).contains(&h.day) { return if bn { "জিলহজের প্রথম দশ দিন".into() } else { "The first ten days of Dhul Hijjah".into() }; }
            if h.month == 12 && h.day == 9 { return if bn { "আরাফার দিন · রোজা ও দোয়ার দিন".into() } else { "The day of Arafah · fasting and supplication".into() }; }
            if h.month == 9 && h.day >= 21 { return if bn { "রমজানের শেষ দশ রাত · লাইলাতুল কদর খোঁজ করুন".into() } else { "Last ten nights of Ramadan · seek Laylat al-Qadr".into() }; }
            if h.month == 9 { return if bn { format!("রমজান {}, ইফতার {}", localize_digits(&h.day.to_string(), true), prayer_core::format::format_hm(schedule.times.maghrib, tz_offset, true, false)) } else { format!("Ramadan {}, Iftar at {}", h.day, prayer_core::format::format_hm(schedule.times.maghrib, tz_offset, false, false)) }; }
            if h.month == 1 && (h.day == 9 || h.day == 10) { return if bn { "তাসুআ ও আশুরার দিন".into() } else { "Tasu'a and Ashura".into() }; }
            if (13..=15).contains(&h.day) { return if bn { "আইয়ামে বীয · সাদা দিন".into() } else { "Ayyam al-Bid · the white days".into() }; }
        }
        if h.month == 9 && h.day >= 21 { return if bn { "রমজানের শেষ দশ রাত · লাইলাতুল কদর খোঁজ করুন".into() } else { "Last ten nights of Ramadan · seek Laylat al-Qadr".into() }; }
    }
    let wd = schedule.date.weekday_mon0();
    if wd == 4 {
        return if bn { "জুমুআ মোবারক · সূরা কাহফ ও দরুদ পাঠের দিন".into() } else { "Jumu'ah Mubarak · a day for Surah al-Kahf and salawat".into() };
    }
    if !shia && (wd == 0 || wd == 3) {
        return if bn { "সোম ও বৃহস্পতিবার রোজার দিন".into() } else { "Monday and Thursday · recommended fasting".into() };
    }
    let (fard, total) = fard_done(layers);
    let next_row = schedule.rows.iter().find(|r| now_ms < r.start);
    let next_text = match next_row {
        Some(r) => {
            let name = if bn { r.name_bn.clone() } else { r.name_en.clone() };
            let time = prayer_core::format::format_hm(r.start, tz_offset, bn, false);
            if bn { format!("পরবর্তী: {} {}", name, time) } else { format!("Next: {} at {}", name, time) }
        }
        None => if bn { "আগামীকাল ফজর".into() } else { "Fajr tomorrow".into() },
    };
    if fard == 0 {
        return if bn { "বিসমিল্লাহ · আজকের ফরজ নামাজ শুরু করুন".into() } else { "Bismillah · begin today's Fard prayers".into() };
    }
    if fard >= total {
        return if all_done(layers) {
            if bn { "আলহামদুলিল্লাহ · আজকের সব স্তর সম্পন্ন".into() } else { "Alhamdulillah · every layer complete today".into() }
        } else {
            if bn { format!("আলহামদুলিল্লাহ · ৫টি ফরজ সম্পন্ন · {}", next_text) } else { format!("Alhamdulillah · 5 of 5 Fard done · {}", next_text) }
        };
    }
    let _ = reflection;
    if bn {
        format!("{} / {} ফরজ সম্পন্ন · {}", localize_digits(&fard.to_string(), true), localize_digits(&total.to_string(), true), next_text)
    } else {
        format!("{} of {} Fard done · {}", fard, total, next_text)
    }
}
