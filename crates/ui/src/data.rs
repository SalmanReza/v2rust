//! Static data models and local asset loaders. Everything is fetched from the
//! app's own bundled assets; nothing here contacts the internet.

use std::collections::HashMap;

use serde::Deserialize;

pub async fn fetch_text(url: &str) -> Result<String, String> {
    let response = gloo_net::http::Request::get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    response.text().await.map_err(|e| format!("{url}: {e}"))
}

pub async fn fetch_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T, String> {
    let response = gloo_net::http::Request::get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    response.json::<T>().await.map_err(|e| format!("{url}: {e}"))
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Guidance {
    pub rakahs: String,
    pub bn: String,
    pub guide: String,
    pub guide_bn: String,
    pub history: String,
    pub history_bn: String,
    pub source: String,
    #[serde(default)]
    pub source_bn: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HijriNote {
    pub title: String,
    pub bn: String,
    pub detail: String,
    pub detail_bn: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEvent {
    pub month: u32,
    #[serde(default)]
    pub day: Option<u32>,
    #[serde(default)]
    pub note_key: String,
    pub title: String,
    pub bn: String,
    pub detail: String,
    pub detail_bn: String,
    pub date_label: String,
    pub date_label_bn: String,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RevelationVerse {
    pub arabic: String,
    pub translation: String,
    pub translation_bn: String,
    pub reference: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Revelation {
    pub id: String,
    pub month: u32,
    #[serde(default)]
    pub months: Vec<u32>,
    pub week: Option<u32>,
    pub day: Option<u32>,
    pub title: String,
    pub title_bn: String,
    pub context: String,
    pub context_bn: String,
    pub verse: RevelationVerse,
    pub suggestion: String,
    pub suggestion_bn: String,
    pub source: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Content {
    #[serde(rename = "prayer_guidance")]
    pub prayer_guidance: HashMap<String, Guidance>,
    #[serde(rename = "hijri_day_notes")]
    pub hijri_day_notes: HashMap<String, HijriNote>,
    #[serde(rename = "quran_revelation_records")]
    pub quran_revelation_records: Vec<Revelation>,
    #[serde(rename = "islamic_history_events")]
    pub islamic_history_events: Vec<HistoryEvent>,
}

impl Content {
    pub fn guidance(&self, key: &str) -> Option<&Guidance> {
        self.prayer_guidance.get(key).or_else(|| self.prayer_guidance.get("nafl_mutlaq"))
    }
    pub fn note(&self, hijri: &prayer_core::hijri::HijriDate) -> Option<&HijriNote> {
        let key = format!("{}-{}", hijri.month, hijri.day);
        self.hijri_day_notes.get(&key)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Surah {
    pub n: u32,
    pub en: String,
    #[serde(rename = "enT")]
    pub meaning: String,
    pub bn: String,
    pub c: u32,
    pub start: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct QuranData {
    pub count: usize,
    pub surahs: Vec<Surah>,
    pub en: Vec<String>,
    pub bn: Vec<String>,
}

impl QuranData {
    /// Global verse index (0-based) -> (surah index, ayah number 1-based, verse start index).
    pub fn locate(&self, index: usize) -> (usize, u32, usize) {
        let mut lo = 0usize;
        let mut hi = self.surahs.len();
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if self.surahs[mid].start <= index { lo = mid; } else { hi = mid; }
        }
        let s = &self.surahs[lo];
        (lo, (index - s.start + 1) as u32, s.start)
    }

    pub fn verse(&self, index: usize, bn: bool) -> &str {
        if bn {
            self.bn.get(index).map(|s| s.as_str()).unwrap_or("")
        } else {
            self.en.get(index).map(|s| s.as_str()).unwrap_or("")
        }
    }

    pub fn surah_label(&self, index: usize, bn: bool) -> String {
        let (si, ayah, _) = self.locate(index);
        let s = &self.surahs[si];
        if bn {
            format!("{} : {}", s.bn, prayer_core::format::localize_digits(&ayah.to_string(), true))
        } else {
            format!("{} {}", s.en, ayah)
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Passages {
    #[serde(default)]
    pub count: usize,
    #[serde(default)]
    pub starts: Vec<usize>,
    #[serde(default)]
    pub sections: Vec<usize>,
    #[serde(default)]
    pub juz: Vec<usize>,
}

impl Passages {
    /// Last passage whose first verse is at or before `verse`.
    pub fn passage_at(&self, verse: usize) -> usize {
        let mut lo = 0usize;
        let mut hi = self.starts.len().saturating_sub(1);
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            if self.starts[mid] <= verse { lo = mid; } else { hi = mid - 1; }
        }
        lo
    }

    pub fn passage_verses(&self, index: usize) -> (usize, usize) {
        let from = self.starts.get(index).copied().unwrap_or(0);
        let to = self.starts.get(index + 1).copied().unwrap_or(self.count);
        (from, to)
    }

    pub fn section_at(&self, verse: usize) -> usize {
        let mut lo = 0usize;
        let mut hi = self.sections.len().saturating_sub(1);
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            if self.sections[mid] <= verse { lo = mid; } else { hi = mid - 1; }
        }
        lo
    }

    /// Passage index range [from, to) for one juz' (1-based).
    pub fn juz_range(&self, juz: usize) -> (usize, usize) {
        if self.juz.is_empty() || juz == 0 || juz > self.juz.len() {
            return (0, 0);
        }
        let from_verse = self.juz[juz - 1];
        let to_verse = if juz < self.juz.len() { self.juz[juz] } else { self.count };
        let from = self.passage_at(from_verse);
        let to = if to_verse >= self.count { self.starts.len() } else { self.passage_at(to_verse) };
        (from, to.max(from))
    }

    /// Juz' numbers read on a Hijri day. Day 30 reads Juz' 30; day 29 reads
    /// Juz' 29 and 30 together in a 29-day month.
    pub fn juz_for_day(day: u32, month_length: i64) -> Vec<usize> {
        let d = day.clamp(1, 30) as usize;
        if d == 29 && month_length == 29 { vec![29, 30] } else { vec![d] }
    }

    pub fn juz_day_range(&self, juz_list: &[usize]) -> (usize, usize) {
        let Some(&first) = juz_list.first() else { return (0, 0) };
        let last = *juz_list.last().unwrap();
        let (from, _) = self.juz_range(first);
        let (_, to) = self.juz_range(last);
        (from, to)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct SectionTitles {
    pub en: Vec<String>,
    pub bn: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WeatherResponse {
    pub current: Option<WeatherCurrent>,
    pub hourly: Option<WeatherHourly>,
    pub daily: Option<WeatherDaily>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WeatherCurrent {
    pub temperature_2m: Option<f64>,
    pub apparent_temperature: Option<f64>,
    pub relative_humidity_2m: Option<f64>,
    pub weather_code: Option<u32>,
    pub wind_speed_10m: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WeatherHourly {
    pub time: Vec<String>,
    pub temperature_2m: Vec<Option<f64>>,
    pub weather_code: Vec<Option<u32>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WeatherDaily {
    pub temperature_2m_max: Vec<Option<f64>>,
    pub temperature_2m_min: Vec<Option<f64>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AirQualityResponse {
    pub current: Option<AirCurrent>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AirCurrent {
    pub us_aqi: Option<f64>,
    pub pm2_5: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Weather {
    pub temp_c: f64,
    pub feels_c: Option<f64>,
    pub humidity: Option<f64>,
    pub code: u32,
    pub wind: Option<f64>,
    pub high_c: Option<f64>,
    pub low_c: Option<f64>,
    pub hours: Vec<(String, f64, u32)>,
    pub aqi: Option<f64>,
    pub updated_ms: i64,
}

fn now_ms() -> i64 {
    js_sys::Date::now() as i64
}

pub async fn fetch_weather(lat: f64, lon: f64, temp_f: bool) -> Result<Weather, String> {
    let units = if temp_f { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" };
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=3{units}"
    );
    let data: WeatherResponse = fetch_json(&url).await?;
    let current = data.current.ok_or("No current weather")?;
    let hourly = data.hourly;
    let daily = data.daily;
    let now_marker = js_sys::Date::new_0().to_iso_string().as_string().unwrap_or_default();
    let stamp = format!("{}T{}", &now_marker[..10.min(now_marker.len())], &now_marker[11..16.min(now_marker.len())]);
    let mut hours = Vec::new();
    if let Some(h) = &hourly {
        let start = h.time.iter().position(|t| t.as_str() >= stamp.as_str()).unwrap_or(0);
        for i in start..(start + 12).min(h.time.len()) {
            if let Some(t) = h.temperature_2m.get(i).and_then(|v| *v) {
                hours.push((h.time[i].chars().skip(11).take(5).collect::<String>(), t, h.weather_code.get(i).and_then(|v| *v).unwrap_or(0)));
            }
        }
    }
    let aqi = fetch_air_quality(lat, lon).await.ok().flatten();
    Ok(Weather {
        temp_c: current.temperature_2m.unwrap_or(0.0),
        feels_c: current.apparent_temperature,
        humidity: current.relative_humidity_2m,
        code: current.weather_code.unwrap_or(0),
        wind: current.wind_speed_10m,
        high_c: daily.as_ref().and_then(|d| d.temperature_2m_max.first().copied().flatten()),
        low_c: daily.as_ref().and_then(|d| d.temperature_2m_min.first().copied().flatten()),
        hours,
        aqi,
        updated_ms: now_ms(),
    })
}

async fn fetch_air_quality(lat: f64, lon: f64) -> Result<Option<f64>, String> {
    let url = format!(
        "https://air-quality-api.open-meteo.com/v1/air-quality?latitude={lat:.4}&longitude={lon:.4}&current=us_aqi&timezone=auto"
    );
    let data: AirQualityResponse = fetch_json(&url).await?;
    Ok(data.current.and_then(|c| c.us_aqi))
}

pub async fn fetch_towns() -> Result<Vec<prayer_core::location::Place>, String> {
    let a = fetch_text("assets/data/towns-part1.tsv").await?;
    let b = fetch_text("assets/data/towns-part2.tsv").await?;
    Ok(prayer_core::location::parse_towns(&[a.as_str(), b.as_str()]))
}
