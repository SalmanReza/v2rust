//! Application state, local persistence and background loaders.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use leptos::prelude::*;
use serde::{Deserialize, Serialize};

use prayer_core::civil::CivilDate;
use prayer_core::ephemeris::{EclipseEstimate, Ephemeris, SkySnapshot};
use prayer_core::hijri::HijriDate;
use prayer_core::location::Place;

use crate::bridge;
use crate::data::{Content, Passages, QuranData, SectionTitles, Weather};
use crate::i18n::{font_by_id, theme_by_name, THEMES};

pub const STORAGE_KEY: &str = "prayer_times_rust_v2";
pub const NOTIFY_KEY: &str = "prayer_times_rust_v2_notified";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub place: Option<String>,
    pub method: String,
    pub school: String,
    pub high_latitude: String,
    pub adjustments: [f64; 6],
    pub hijri_adjust: i32,
    pub theme: String,
    pub language: String,
    pub font: String,
    pub compact: bool,
    pub clock12: bool,
    pub temp_f: bool,
    pub sound: bool,
    pub tick_sound: bool,
    pub tick_style: String,
    pub notifications: bool,
    pub startup: bool,
    pub reminders: [i32; 5],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lat: None,
            lon: None,
            place: None,
            method: "karachi".into(),
            school: "hanafi".into(),
            high_latitude: "none".into(),
            adjustments: [0.0; 6],
            hijri_adjust: 0,
            theme: "Obsidian".into(),
            language: "en".into(),
            font: "outfit".into(),
            compact: false,
            clock12: false,
            temp_f: false,
            sound: true,
            tick_sound: true,
            tick_style: "wooden".into(),
            notifications: false,
            startup: false,
            reminders: [10, 10, 10, 10, 10],
        }
    }
}

impl Settings {
    pub fn sanitize(mut self) -> Self {
        if !self.lat.map(|v| v.is_finite() && v.abs() <= 90.0).unwrap_or(false)
            || !self.lon.map(|v| v.is_finite() && v.abs() <= 180.0).unwrap_or(false)
        {
            self.lat = None;
            self.lon = None;
            self.place = None;
        }
        self.method = prayer_core::prayer::method(&self.method).key.to_string();
        self.school = prayer_core::prayer::school(&self.school).key.to_string();
        if !["none", "middle", "seventh", "angle"].contains(&self.high_latitude.as_str()) {
            self.high_latitude = "none".into();
        }
        for v in self.adjustments.iter_mut() {
            *v = v.clamp(-60.0, 60.0);
        }
        self.hijri_adjust = self.hijri_adjust.clamp(-3, 3);
        self.theme = theme_by_name(&self.theme).name.to_string();
        if self.language != "bn" {
            self.language = "en".into();
        }
        self.font = font_by_id(&self.font).id.to_string();
        if !["wooden", "soft", "crystal"].contains(&self.tick_style.as_str()) {
            self.tick_style = "wooden".into();
        }
        for v in self.reminders.iter_mut() {
            *v = (*v).clamp(0, 120);
        }
        self
    }

    pub fn bn(&self) -> bool {
        self.language == "bn"
    }

    pub fn prayer_options(&self, ramadan: bool) -> prayer_core::prayer::PrayerOptions {
        prayer_core::prayer::PrayerOptions {
            method: self.method.clone(),
            school: self.school.clone(),
            high_latitude: self.high_latitude.clone(),
            ramadan,
            adjustments: self.adjustments,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Persisted {
    pub version: String,
    pub settings: Settings,
    pub history: HashMap<String, Vec<String>>,
}

impl Default for Persisted {
    fn default() -> Self {
        Self { version: prayer_core::VERSION.to_string(), settings: Settings::default(), history: HashMap::new() }
    }
}

pub fn load_persisted() -> Persisted {
    let mut data: Persisted = bridge::storage_get(STORAGE_KEY)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    data.settings = data.settings.sanitize();
    data.version = prayer_core::VERSION.to_string();
    // Drop malformed history entries and duplicate ids.
    let mut clean = HashMap::new();
    for (key, mut ids) in data.history {
        if CivilDate::parse_iso(&key).is_none() {
            continue;
        }
        ids.sort();
        ids.dedup();
        clean.insert(key, ids);
    }
    data.history = clean;
    data
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Tracker,
    Daily,
    Quran,
    Astronomy,
    Settings,
    About,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Modal {
    None,
    Guidance(String),
    Countdown,
    Keyboard,
}

#[derive(Clone, Copy, Debug)]
pub struct HijriView {
    pub date: HijriDate,
    pub crescent: bool,
    pub month_len: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct WeatherState {
    pub data: Option<Weather>,
    pub error: Option<String>,
    pub loading: bool,
}

#[derive(Clone, Debug)]
pub struct EphemState {
    pub status: &'static str,
    pub message: String,
    pub segments: usize,
}

thread_local! {
    static EPHEM: RefCell<Option<Rc<Ephemeris>>> = const { RefCell::new(None) };
    static TOWNS: RefCell<Vec<Place>> = const { RefCell::new(Vec::new()) };
    static LOADED_TOWNS: RefCell<bool> = const { RefCell::new(false) };
}

pub fn set_ephemeris(ephem: Rc<Ephemeris>) {
    EPHEM.with(|cell| *cell.borrow_mut() = Some(ephem));
}

pub fn with_ephemeris<R>(f: impl FnOnce(&Ephemeris) -> R) -> Option<R> {
    EPHEM.with(|cell| cell.borrow().as_ref().map(|e| f(e.as_ref())))
}

pub fn ephemeris_rc() -> Option<Rc<Ephemeris>> {
    EPHEM.with(|cell| cell.borrow().clone())
}

pub fn set_towns(places: Vec<Place>) {
    TOWNS.with(|cell| *cell.borrow_mut() = places);
    LOADED_TOWNS.with(|cell| *cell.borrow_mut() = true);
}

pub fn towns_loaded() -> bool {
    LOADED_TOWNS.with(|cell| *cell.borrow())
}

pub fn with_towns<R>(f: impl FnOnce(&[Place]) -> R) -> Option<R> {
    if !towns_loaded() {
        return None;
    }
    TOWNS.with(|cell| Some(f(cell.borrow().as_slice())))
}

#[derive(Clone, Copy)]
pub struct Ctx {
    pub now: RwSignal<i64>,
    pub tz: RwSignal<i32>,
    pub today: RwSignal<CivilDate>,
    pub selected: RwSignal<CivilDate>,
    pub page: RwSignal<Page>,
    pub settings: RwSignal<Settings>,
    pub history: RwSignal<HashMap<String, Vec<String>>>,
    pub ephem: RwSignal<EphemState>,
    pub ready: RwSignal<bool>,
    pub snapshot: RwSignal<Option<SkySnapshot>>,
    pub hijri: RwSignal<Option<HijriView>>,
    pub weather: RwSignal<WeatherState>,
    pub toast: RwSignal<Option<String>>,
    pub content: RwSignal<Option<Content>>,
    pub reflections: RwSignal<Vec<(String, String, String)>>,
    pub quran: RwSignal<Option<QuranData>>,
    pub passages: RwSignal<Option<Passages>>,
    pub sections: RwSignal<Option<SectionTitles>>,
    pub towns_ready: RwSignal<bool>,
    pub towns_loading: RwSignal<bool>,
    pub towns_error: RwSignal<Option<String>>,
    pub modal: RwSignal<Modal>,
    pub eclipse: RwSignal<Option<EclipseEstimate>>,
    pub eclipse_for: RwSignal<i64>,
}

impl Ctx {
    pub fn new() -> Self {
        let saved = load_persisted();
        let now = bridge::now_ms();
        let tz = bridge::tz_offset_now();
        let today = bridge::local_today(tz);
        Self {
            now: RwSignal::new(now),
            tz: RwSignal::new(tz),
            today: RwSignal::new(today),
            selected: RwSignal::new(today),
            page: RwSignal::new(Page::Dashboard),
            settings: RwSignal::new(saved.settings),
            history: RwSignal::new(saved.history),
            ephem: RwSignal::new(EphemState { status: "loading", message: "Loading DE442S ephemeris…".into(), segments: 0 }),
            ready: RwSignal::new(false),
            snapshot: RwSignal::new(None),
            hijri: RwSignal::new(None),
            weather: RwSignal::new(WeatherState { data: None, error: None, loading: false }),
            toast: RwSignal::new(None),
            content: RwSignal::new(None),
            reflections: RwSignal::new(Vec::new()),
            quran: RwSignal::new(None),
            passages: RwSignal::new(None),
            sections: RwSignal::new(None),
            towns_ready: RwSignal::new(false),
            towns_loading: RwSignal::new(false),
            towns_error: RwSignal::new(None),
            modal: RwSignal::new(Modal::None),
            eclipse: RwSignal::new(None),
            eclipse_for: RwSignal::new(0),
        }
    }

    pub fn persist(&self) {
        let saved = Persisted {
            version: prayer_core::VERSION.to_string(),
            settings: self.settings.get_untracked(),
            history: self.history.get_untracked(),
        };
        if let Ok(text) = serde_json::to_string(&saved) {
            bridge::storage_set(STORAGE_KEY, &text);
        }
    }

    pub fn notify(&self, message: impl Into<String>) {
        let text = message.into();
        self.toast.set(Some(text));
    }

    pub fn bn(&self) -> bool {
        self.settings.get().bn()
    }

    pub fn theme(&self) -> &'static crate::i18n::Theme {
        let name = self.settings.get().theme;
        THEMES.iter().find(|t| t.name == name).unwrap_or(&THEMES[0])
    }

    pub fn toggle_part(&self, date: CivilDate, part_id: &str, layer: crate::schedule::Layer, enabled: bool) {
        if !enabled {
            return;
        }
        let mut changed_to = false;
        let key = date.iso();
        self.history.update(|history| {
            let list = history.entry(key.clone()).or_default();
            if let Some(pos) = list.iter().position(|x| x == part_id) {
                list.remove(pos);
            } else {
                list.push(part_id.to_string());
                changed_to = true;
            }
            list.sort();
        });
        self.persist();
        let s = self.settings.get_untracked();
        if s.sound && s.tick_sound {
            if changed_to {
                bridge::bridge_tick(layer.sound(), &s.tick_style);
                let layers = crate::schedule::build_schedule(
                    date,
                    s.lat.unwrap_or(0.0),
                    s.lon.unwrap_or(0.0),
                    bridge::tz_offset_for(date),
                    &s.prayer_options(false),
                    None,
                )
                .map(|sched| crate::schedule::ring_layers(&sched, &self.history.get_untracked()))
                .unwrap_or_default();
                if crate::schedule::all_done(&layers) {
                    bridge::bridge_tick("chime", &s.tick_style);
                }
            } else {
                bridge::bridge_tick(layer.sound(), &s.tick_style);
            }
        }
    }

    pub fn add_place(&self, lat: f64, lon: f64, place: Option<String>) {
        self.settings.update(|s| {
            s.lat = Some(lat);
            s.lon = Some(lon);
            s.place = place;
        });
        self.persist();
    }
}

// ---------------------------------------------------------------------------
// Background data loaders
// ---------------------------------------------------------------------------

pub fn spawn_startup_loads(ctx: Ctx) {
    // Content and reflections: bundled JSON.
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(content) = crate::data::fetch_json::<Content>("assets/data/content.json").await {
            ctx.content.set(Some(content));
        }
        if let Ok(reflections) = crate::data::fetch_json::<Vec<(String, String, String)>>("assets/data/reflections.json").await {
            ctx.reflections.set(reflections);
        }
    });

    // Qur'an and passage metadata: bundled JSON, loaded in the background.
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(quran) = crate::data::fetch_json::<QuranData>("assets/data/quran.json").await {
            ctx.quran.set(Some(quran));
        }
        if let Ok(passages) = crate::data::fetch_json::<Passages>("assets/data/passages.json").await {
            ctx.passages.set(Some(passages));
        }
        if let Ok(sections) = crate::data::fetch_json::<SectionTitles>("assets/data/quran-sections.json").await {
            ctx.sections.set(Some(sections));
        }
    });

    // DE442S kernel: two parts, joined and checksum-verified in Rust.
    wasm_bindgen_futures::spawn_local(async move {
        let result: Result<Ephemeris, String> = async {
            let p1 = fetch_bytes("kernel-part1/de442s.bsp.001").await?;
            let p2 = fetch_bytes("kernel-part2/de442s.bsp.002").await?;
            Ephemeris::from_parts(&p1, &p2)
        }
        .await;
        match result {
            Ok(ephem) => {
                let count = ephem.segment_count();
                set_ephemeris(Rc::new(ephem));
                ctx.ephem.set(EphemState { status: "ready", message: "DE442S kernel loaded · checksum verified".into(), segments: count });
                ctx.ready.set(true);
            }
            Err(error) => {
                ctx.ephem.set(EphemState { status: "error", message: format!("DE442S kernel unavailable: {error}. Live positions fall back to no ephemeris."), segments: 0 });
                ctx.ready.set(false);
            }
        }
    });
}

async fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let response = gloo_net::http::Request::get(url)
        .send()
        .await
        .map_err(|e| format!("{url}: {e}"))?;
    if !response.ok() {
        return Err(format!("{url}: HTTP {}", response.status()));
    }
    response.binary().await.map_err(|e| format!("{url}: {e}"))
}

pub fn ensure_towns(ctx: Ctx) {
    if ctx.towns_ready.get_untracked() || ctx.towns_loading.get_untracked() {
        return;
    }
    ctx.towns_loading.set(true);
    ctx.towns_error.set(None);
    wasm_bindgen_futures::spawn_local(async move {
        match crate::data::fetch_towns().await {
            Ok(places) => {
                set_towns(places);
                ctx.towns_ready.set(true);
            }
            Err(error) => ctx.towns_error.set(Some(error)),
        }
        ctx.towns_loading.set(false);
    });
}

pub fn fetch_weather_for(ctx: Ctx) {
    let s = ctx.settings.get_untracked();
    let (Some(lat), Some(lon)) = (s.lat, s.lon) else {
        ctx.weather.set(WeatherState { data: None, error: None, loading: false });
        return;
    };
    ctx.weather.update(|w| w.loading = true);
    let temp_f = s.temp_f;
    wasm_bindgen_futures::spawn_local(async move {
        match crate::data::fetch_weather(lat, lon, temp_f).await {
            Ok(data) => ctx.weather.set(WeatherState { data: Some(data), error: None, loading: false }),
            Err(error) => ctx.weather.update(|w| { w.loading = false; w.error = Some(error); }),
        }
    });
}
