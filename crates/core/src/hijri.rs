//! Hijri date: predicted locally from crescent visibility with DE442S (Odeh
//! criterion), or a tabular Umm al-Qura-style estimate outside the kernel span,
//! before 1440 AH and beyond the polar circles.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::astronomy::{angular_separation_deg, equatorial_from_altaz, gmst_degrees, DEG, RAD};
use crate::civil::{CivilDate, DAY_MS};
use crate::ephemeris::{
    crescent_width_arcmin, nearest_new_moon_jd, odeh_v, odeh_zone, topocentric_az_alt, Ephemeris, KERNEL_FIRST_MS,
    KERNEL_LAST_MS, NAIF_MOON, NAIF_SUN,
};

pub const REF_YEAR: i32 = 1447;
pub const EPOCH_YEAR: i32 = 1440;
pub const POLAR_LIMIT: f64 = 66.56;
const SYNODIC: f64 = 29.530_588_853;
const EPOCH_K: i32 = (EPOCH_YEAR - REF_YEAR) * 12; // -84
const REF_NEW_MOON_JD: f64 = 2_460_851.94;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HijriDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

pub fn hijri_of_lunation(k: i32) -> (i32, u32) {
    (REF_YEAR + k.div_euclid(12), (k.rem_euclid(12) + 1) as u32)
}

pub fn crescent_applies(latitude: f64) -> bool {
    latitude.is_finite() && latitude.abs() <= POLAR_LIMIT
}

#[derive(Clone, Copy, Debug)]
pub struct EveningResult {
    pub visible: bool,
    pub zone: &'static str,
    pub v: f64,
    pub lag_minutes: f64,
    pub sunset_ms: Option<i64>,
    pub moonset_ms: Option<i64>,
}

/// Stateful, memoised crescent-visibility engine for one saved location.
/// One chain of months runs from Muharram 1440 AH, so every date is a fixed
/// function of the location.
pub struct CrescentEngine<'a> {
    pub ephem: &'a Ephemeris,
    pub lat: f64,
    pub lon: f64,
    visible: HashMap<i64, Option<bool>>,
    chain: Vec<Option<i64>>,
    ref_jd: Option<f64>,
}

impl<'a> CrescentEngine<'a> {
    pub fn new(ephem: &'a Ephemeris, lat: f64, lon: f64) -> Self {
        Self { ephem, lat, lon, visible: HashMap::new(), chain: Vec::new(), ref_jd: None }
    }

    fn in_span(&self, utc_ms: i64) -> bool {
        (KERNEL_FIRST_MS..=KERNEL_LAST_MS).contains(&utc_ms)
    }

    /// Crescent geometry on the evening of civil day number `n` (days since 1970-01-01).
    pub fn evening_crescent(&self, n: i64) -> Option<EveningResult> {
        let noon_ms = n * DAY_MS + 12 * 3_600_000 - ((self.lon / 15.0) * 3_600_000.0).round() as i64;
        if !self.in_span(noon_ms) {
            return None;
        }
        let start = noon_ms;
        let sunset = self.ephem.find_crossing(NAIF_SUN, start, start + 20 * 3_600_000, self.lat, self.lon, -0.8333, false);
        let moonset = self.ephem.find_crossing(NAIF_MOON, start, start + 26 * 3_600_000, self.lat, self.lon, -0.8333, false);
        let base = EveningResult { visible: false, zone: "D", v: f64::NAN, lag_minutes: f64::NAN, sunset_ms: sunset, moonset_ms: moonset };
        let (Some(sunset), Some(moonset)) = (sunset, moonset) else {
            return Some(base);
        };
        if moonset <= sunset {
            return Some(EveningResult { lag_minutes: (moonset - sunset) as f64 / 60_000.0, ..base });
        }
        let lag_minutes = (moonset - sunset) as f64 / 60_000.0;
        let best_ms = sunset + ((moonset - sunset) as f64 * 4.0 / 9.0).round() as i64;
        let (moon_g, sun_g, moon_topo, sun_topo) = match self.ephem.topocentric_vectors(best_ms, self.lat, self.lon) {
            Ok(v) => v,
            Err(_) => return Some(EveningResult { lag_minutes, ..base }),
        };
        let (moon_alt, moon_az) = topocentric_az_alt(moon_g, self.lat, self.lon, best_ms);
        let (sun_alt, sun_az) = topocentric_az_alt(sun_g, self.lat, self.lon, best_ms);
        let arc_v = moon_alt - sun_alt;
        let arc_l = angular_separation_deg(moon_topo, sun_topo);
        let w = crescent_width_arcmin(moon_topo, arc_l);
        let v = odeh_v(arc_v, w);
        let zone = odeh_zone(v);
        let visible = matches!(zone, "A" | "B" | "C");
        let _ = (moon_az, sun_az);
        Some(EveningResult { visible, zone, v, lag_minutes, sunset_ms: Some(sunset), moonset_ms: Some(moonset) })
    }

    fn visible_on(&mut self, n: i64) -> Option<bool> {
        if let Some(value) = self.visible.get(&n) {
            return *value;
        }
        let value = self.evening_crescent(n).map(|r| r.visible);
        self.visible.insert(n, value);
        value
    }

    fn conjunction_jd(&mut self, k: i32) -> f64 {
        let base = match self.ref_jd {
            Some(jd) => jd,
            None => {
                let jd = nearest_new_moon_jd(self.ephem, REF_NEW_MOON_JD).unwrap_or(REF_NEW_MOON_JD);
                self.ref_jd = Some(jd);
                jd
            }
        };
        nearest_new_moon_jd(self.ephem, base + k as f64 * SYNODIC).unwrap_or(base + k as f64 * SYNODIC)
    }

    fn conjunction_ms(&mut self, k: i32) -> i64 {
        let jd = self.conjunction_jd(k);
        ((jd - 2_440_587.5) * DAY_MS as f64).round() as i64 - 69_000
    }

    /// Civil day number of the evening that starts lunation `k`.
    pub fn month_start_evening(&mut self, k: i32) -> Option<i64> {
        if k < EPOCH_K || !crescent_applies(self.lat) {
            return None;
        }
        if self.chain.is_empty() {
            let c = self.conjunction_ms(EPOCH_K);
            let anchor = if self.in_span(c - 2 * DAY_MS) { Some(self.anchor_evening(EPOCH_K)) } else { None };
            self.chain.push(anchor);
        }
        while self.chain.len() <= (k - EPOCH_K) as usize {
            let last = *self.chain.last().unwrap_or(&None);
            let k_next = EPOCH_K + self.chain.len() as i32;
            let next_c = self.conjunction_ms(k_next) + 3 * DAY_MS;
            if last.is_none() || !self.in_span(next_c) {
                self.chain.push(None);
                if last.is_none() {
                    return None;
                }
                continue;
            }
            let s = last.unwrap();
            let next = match self.visible_on(s + 29) {
                Some(true) => Some(s + 29),
                Some(false) => Some(s + 30),
                None => None,
            };
            self.chain.push(next);
        }
        let index = (k - EPOCH_K) as usize;
        self.chain.get(index).copied().flatten()
    }

    fn anchor_evening(&mut self, k: i32) -> i64 {
        let c = self.conjunction_ms(k);
        let local = (c as f64 + (self.lon / 15.0) * 3_600_000.0).div_euclid(DAY_MS as f64).floor() as i64;
        for n in local..=local + 3 {
            if self.visible_on(n) == Some(true) {
                return n;
            }
        }
        local + 1
    }

    /// Predicted Hijri date during the daytime of civil day number `n`.
    pub fn hijri_of_day(&mut self, n: i64) -> Option<HijriDate> {
        if !crescent_applies(self.lat) {
            return None;
        }
        if !self.in_span(n * DAY_MS) {
            return None;
        }
        let c0 = self.conjunction_ms(0);
        let k0 = (((n as f64 + 0.5) * DAY_MS as f64 - c0 as f64) / (SYNODIC * DAY_MS as f64)).round() as i32;
        for k in (k0 - 2)..=(k0 + 1) {
            let Some(a) = self.month_start_evening(k) else { continue };
            let Some(b) = self.month_start_evening(k + 1) else { continue };
            if n > a && n <= b {
                let (year, month) = hijri_of_lunation(k);
                return Some(HijriDate { year, month, day: (n - a) as u32 });
            }
        }
        None
    }

    pub fn hijri_of_date(&mut self, date: CivilDate) -> Option<HijriDate> {
        self.hijri_of_day(date.days_since_epoch())
    }

    /// Length (29 or 30) of a predicted Hijri month.
    pub fn month_length(&mut self, year: i32, month: u32) -> Option<i64> {
        let k = (year - REF_YEAR) * 12 + (month as i32 - 1);
        let a = self.month_start_evening(k)?;
        let b = self.month_start_evening(k + 1)?;
        Some(b - a)
    }
}

/// Tabular Umm al-Qura-style fallback used before 1440 AH, outside the kernel
/// span, or beyond the polar circles. It is intentionally labelled as an estimate.
/// Kuwaiti algorithm (30-year leap cycle), civil epoch 622-07-16 (Julian).
pub fn tabular_hijri_parts(date: CivilDate) -> HijriDate {
    let jd = date.days_since_epoch() + 2_440_588;
    let l0 = jd - 1_948_440 + 10_632;
    let n = (l0 - 1).div_euclid(10_631);
    let mut l = l0 - 10_631 * n + 354;
    let j = ((10_985 - l).div_euclid(5_316)) * ((50 * l).div_euclid(17_719))
        + (l.div_euclid(5_670)) * ((43 * l).div_euclid(15_238));
    l -= ((30 - j).div_euclid(15)) * ((17_719 * j).div_euclid(50) + (15_238 * j).div_euclid(43) - l);
    l += 29;
    let mut year = 30 * n + j - 30;
    let mut month = (24 * l).div_euclid(709);
    let mut day = l - (709 * month).div_euclid(24);
    if month > 12 {
        month -= 12;
        year += 1;
    }
    if day < 1 {
        day = 1;
    }
    HijriDate { year: year as i32, month: month.clamp(1, 12) as u32, day: day.clamp(1, 30) as u32 }
}

/// Best available Hijri date with an explicit source label.
#[derive(Clone, Copy, Debug)]
pub enum HijriSource {
    Crescent,
    Estimate,
}

pub struct HijriResult {
    pub date: HijriDate,
    pub source: HijriSource,
}

pub fn hijri_for(
    date: CivilDate,
    ephem: Option<&Ephemeris>,
    engine: Option<&mut CrescentEngine>,
    latitude: Option<f64>,
    adjust_days: i32,
) -> HijriResult {
    let shifted = date.add_days(adjust_days as i64);
    if let (Some(engine), Some(lat)) = (engine, latitude) {
        if let Some(h) = engine.hijri_of_date(shifted) {
            let _ = lat;
            return HijriResult { date: h, source: HijriSource::Crescent };
        }
    }
    let _ = ephem;
    HijriResult { date: tabular_hijri_parts(shifted), source: HijriSource::Estimate }
}

/// Local-noon clock helper for evening crescent tests (exposed for the UI).
pub fn evening_visibility(
    ephem: &Ephemeris,
    lat: f64,
    lon: f64,
    date: CivilDate,
) -> Option<EveningResult> {
    let engine = CrescentEngine::new(ephem, lat, lon);
    engine.evening_crescent(date.days_since_epoch())
}

// Keep imports used by tests and future UI readouts.
pub fn _eq_from_altaz(alt: f64, az: f64, lat: f64) -> (f64, f64) {
    equatorial_from_altaz(alt, az, lat)
}
pub fn _gmst(utc_ms: i64) -> f64 {
    gmst_degrees(utc_ms)
}
const _: f64 = RAD;
const _: f64 = DEG;
