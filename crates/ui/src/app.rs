//! Prayer Times 2.0.0 — Rust WebAssembly interface.
//! The shell, live dashboard, observatory astrolabe and guidance dialogs.

use gloo_timers::callback::Interval;
use leptos::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use prayer_core::civil::{local_datetime, CivilDate};
use prayer_core::format::{
    format_duration, format_gregorian, format_hijri, format_hm, format_hms, localize_digits,
};
use prayer_core::hijri::tabular_hijri_parts;
use prayer_core::prayer::{method as get_method, school as get_school};
use prayer_core::ephemeris::SkySnapshot;

use crate::astro::{astrolabe_svg, progress_svg};
use crate::bridge::{self, now_ms as js_now};
use crate::i18n::{
    compass, font_stack, prayer_name, theme_by_name, theme_css, tr, weather_text,
};
use crate::schedule::{all_done, build_schedule, day_status, fard_done, is_done, ring_layers, DaySchedule, Layer};
use crate::state::{
    self, fetch_weather_for, spawn_startup_loads, Ctx, HijriView, Modal, Page, Settings, NOTIFY_KEY,
};
use crate::views::{AboutPage, AstronomyPage, DailyPage, LocationSetup, QuranPage, SettingsPage, TrackerPage};

pub fn icon(name: &str) -> &'static str {
    match name {
        "dashboard" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 13h7V4H4v9Zm0 7h7v-5H4v5Zm9 0h7v-9h-7v9Zm0-16v5h7V4h-7Z"/></svg>"##,
        "tracker" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3a9 9 0 1 0 9 9h-2a7 7 0 1 1-7-7V3Zm1 4h-2v6l4.8 2.9 1-1.7L13 12V7Z"/></svg>"##,
        "daily" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 3h9l4 4v14H6V3Zm2 2v14h9V8h-3V5H8Zm2 5h5v1.6h-5V10Zm0 3.2h5v1.6h-5v-1.6Zm0 3.2h3.5V18H10v-1.6Z"/></svg>"##,
        "quran" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5.5C6.8 4 9.5 4.3 12 6.2c2.5-1.9 5.2-2.2 8-.7v13.2c-2.8-1.5-5.5-1.2-8 .7-2.5-1.9-5.2-2.2-8-.7V5.5Zm2 1.8v9.3c1.9-.4 3.8 0 5.5 1.1V8.4C9.8 7.3 7.9 6.9 6 7.3Zm10 0v10.4c-1.2-.8-2.5-1.2-3.9-1.2V8.3c1.3-.6 2.6-.7 3.9-.4Z"/></svg>"##,
        "astro" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2a10 10 0 1 0 10 10h-2a8 8 0 1 1-8-8V2Zm0 5a5 5 0 1 0 5 5h-2a3 3 0 1 1-3-3V7Zm1-5v6l5-3-5-3Z"/></svg>"##,
        "settings" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path fill-rule="evenodd" d="M10.15 2.35h3.7l.42 2.2c.53.18 1.03.42 1.48.72l1.95-1.14 2.62 2.62-1.14 1.95c.3.45.54.95.72 1.48l2.2.42v3.7l-2.2.42c-.18.53-.42 1.03-.72 1.48l1.14 1.95-2.62 2.62-1.95-1.14c-.45.3-.95.54-1.48.72l-.42 2.2h-3.7l-.42-2.2a7.2 7.2 0 0 1-1.48-.72l-1.95 1.14-2.62-2.62 1.14-1.95a7.2 7.2 0 0 1-.72-1.48l-2.2-.42v-3.7l2.2-.42c.18-.53.42-1.03.72-1.48L4.1 6.75l2.62-2.62 1.95 1.14c.45-.3.95-.54 1.48-.72l.42-2.2ZM12 9.1a2.9 2.9 0 1 0 0 5.8 2.9 2.9 0 0 0 0-5.8Z"/></svg>"##,
        "about" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M11 10h2v8h-2v-8Zm0-4h2v2h-2V6Zm1-4a10 10 0 1 0 0 20 10 10 0 0 0 0-20Zm0 2a8 8 0 1 1 0 16 8 8 0 0 1 0-16Z"/></svg>"##,
        "location" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2a7 7 0 0 0-7 7c0 5.2 7 13 7 13s7-7.8 7-13a7 7 0 0 0-7-7Zm0 9.5A2.5 2.5 0 1 1 12 6.5a2.5 2.5 0 0 1 0 5Z"/></svg>"##,
        "fullscreen" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 4h6v2H6v4H4V4Zm10 0h6v6h-2V6h-4V4ZM4 14h2v4h4v2H4v-6Zm14 0h2v6h-6v-2h4v-4Z"/></svg>"##,
        "refresh" => r##"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5a7 7 0 0 1 6.4 4H16v2h6V5h-2v2.3A9 9 0 1 0 21 12h-2a7 7 0 1 1-7-7Z"/></svg>"##,
        _ => "",
    }
}

pub fn update_settings(ctx: Ctx, change: impl FnOnce(&mut Settings)) {
    ctx.settings.update(|s| {
        change(s);
        let clean = s.clone().sanitize();
        *s = clean;
    });
    ctx.persist();
}

pub fn current_schedule(ctx: Ctx, date: CivilDate) -> Option<(DaySchedule, i32)> {
    let s = ctx.settings.get();
    let lat = s.lat?;
    let lon = s.lon?;
    let tz = bridge::tz_offset_for(date);
    let hijri = ctx.hijri.get().map(|h| h.date);
    let options = s.prayer_options(hijri.map(|h| h.month == 9).unwrap_or(false));
    build_schedule(date, lat, lon, tz, &options, hijri.as_ref()).ok().map(|sched| (sched, tz))
}

#[component]
pub fn App() -> impl IntoView {
    let ctx = Ctx::new();
    provide_context(ctx);
    spawn_startup_loads(ctx);

    let theme_style = Signal::derive(move || {
        let s = ctx.settings.get();
        let theme = theme_by_name(&s.theme);
        theme_css(theme, font_stack(&s.font))
    });

    // Document language, title and body class follow the saved preferences.
    Effect::new(move |_| {
        let s = ctx.settings.get();
        bridge::set_document_lang(s.bn());
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            doc.set_title(if s.bn() { "নামাজের সময় — রাস্ট সংস্করণ" } else { "Prayer Times — Rust Edition" });
            if let Some(body) = doc.body() {
                let _ = body.set_attribute("data-mode", theme_by_name(&s.theme).mode);
                if let Some(app_el) = doc.query_selector(".app").ok().flatten() {
                    let _ = app_el.set_attribute("data-compact", if s.compact { "true" } else { "false" });
                }
                let _ = body;
            }
        }
    });

    // Live sky snapshot from DE442S: refreshed every second while the kernel is ready.
    Effect::new(move |_| {
        let now = ctx.now.get();
        let ready = ctx.ready.get();
        let s = ctx.settings.get();
        if !ready {
            ctx.snapshot.set(None);
            return;
        }
        let (Some(lat), Some(lon)) = (s.lat, s.lon) else {
            ctx.snapshot.set(None);
            return;
        };
        let snap = state::with_ephemeris(|e| e.sky_snapshot(now, lat, lon).ok()).flatten();
        ctx.snapshot.set(snap);
    });

    // Predicted or estimated Hijri date whenever the date, location, kernel or adjustment changes.
    Effect::new(move |_| {
        let date = ctx.selected.get();
        let s = ctx.settings.get();
        let ready = ctx.ready.get();
        let (Some(lat), Some(lon)) = (s.lat, s.lon) else {
            ctx.hijri.set(None);
            return;
        };
        let shifted = date.add_days(s.hijri_adjust as i64);
        let crescent = if ready {
            state::with_ephemeris(|e| {
                let mut engine = prayer_core::hijri::CrescentEngine::new(e, lat, lon);
                engine.hijri_of_date(shifted).map(|h| (h, engine.month_length(h.year, h.month)))
            })
            .flatten()
        } else {
            None
        };
        let view = match crescent {
            Some((h, month_len)) => HijriView { date: h, crescent: true, month_len },
            None => HijriView { date: tabular_hijri_parts(shifted), crescent: false, month_len: None },
        };
        ctx.hijri.set(Some(view));
    });

    // When the town list finishes loading, fill a missing place name from the saved coordinates.
    Effect::new(move |_| {
        if !ctx.towns_ready.get() {
            return;
        }
        let s = ctx.settings.get_untracked();
        if s.place.is_some() {
            return;
        }
        if let (Some(lat), Some(lon)) = (s.lat, s.lon) {
            let found = state::with_towns(|places| prayer_core::location::nearest_place(places, lat, lon).cloned()).flatten();
            if let Some(p) = found {
                ctx.settings.update(|st| st.place = Some(format!("{}, {}", p.name, p.country)));
                ctx.persist();
            }
        }
    });

    // Weather follows the saved coordinates and temperature unit only.
    let weather_key = Memo::new(move |_| {
        let s = ctx.settings.get();
        (s.lat, s.lon, s.temp_f)
    });
    Effect::new(move |_| {
        let _ = weather_key.get();
        fetch_weather_for(ctx);
    });

    // One-second live ticker: clock, local date rollover, reminders and tray text.
    let ticker = Interval::new(1000, move || {
        let now = js_now();
        let tz = bridge::tz_offset_now();
        ctx.tz.set(tz);
        let today = local_datetime(now, tz).date;
        let old_today = ctx.today.get_untracked();
        if old_today != today {
            let was_today = ctx.selected.get_untracked() == old_today;
            ctx.today.set(today);
            if was_today {
                ctx.selected.set(today);
            }
        }
        ctx.now.set(now);
        live_reminders(ctx, now, today, tz);
        update_tray(ctx, now, tz);
    });
    ticker.forget();

    // Refresh weather every fifteen minutes.
    let weather_timer = Interval::new(15 * 60 * 1000, move || {
        let w = ctx.weather.get_untracked();
        if ctx.settings.get_untracked().lat.is_some() && (w.data.is_some() || w.error.is_some()) {
            fetch_weather_for(ctx);
        }
    });
    weather_timer.forget();

    // Global keyboard shortcuts.
    let key_handler = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |ev: web_sys::KeyboardEvent| {
        let key = ev.key();
        let target_tag = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .map(|e| e.tag_name().to_lowercase())
            .unwrap_or_default();
        let typing = matches!(target_tag.as_str(), "input" | "textarea" | "select");
        if key == "Escape" {
            ctx.modal.set(Modal::None);
            return;
        }
        if typing {
            return;
        }
        if key == "F11" {
            ev.prevent_default();
            bridge::bridge_fullscreen();
            return;
        }
        if key == "?" {
            ctx.modal.update(|m| *m = if *m == Modal::Keyboard { Modal::None } else { Modal::Keyboard });
            return;
        }
        if ctx.modal.get_untracked() != Modal::None {
            return;
        }
        match key.as_str() {
            "1" => ctx.page.set(Page::Dashboard),
            "2" => ctx.page.set(Page::Tracker),
            "3" => ctx.page.set(Page::Daily),
            "4" => ctx.page.set(Page::Quran),
            "5" => ctx.page.set(Page::Astronomy),
            "6" => ctx.page.set(Page::Settings),
            "7" => ctx.page.set(Page::About),
            "ArrowLeft" if ctx.page.get_untracked() == Page::Dashboard => ctx.selected.update(|d| *d = d.add_days(-1)),
            "ArrowRight" if ctx.page.get_untracked() == Page::Dashboard => ctx.selected.update(|d| *d = d.add_days(1)),
            "Home" => ctx.selected.set(ctx.today.get_untracked()),
            "t" | "T" => {
                let dark = theme_by_name(&ctx.settings.get_untracked().theme).mode == "dark";
                let next = crate::i18n::THEMES.iter().find(|t| (t.mode == "light") == dark).copied();
                if let Some(t) = next {
                    update_settings(ctx, |s| s.theme = t.name.to_string());
                }
            }
            _ => {}
        }
    });
    if let Some(window) = web_sys::window() {
        let _ = window.add_event_listener_with_callback("keydown", key_handler.as_ref().unchecked_ref());
    }
    key_handler.forget();

    view! {
        <div class="app" style=move || theme_style.get() data-mode=move || theme_by_name(&ctx.settings.get().theme).mode class:compact=move || ctx.settings.get().compact>
            <div class="backdrop" aria-hidden="true"><span class="orb orb-a"></span><span class="orb orb-b"></span><span class="grain"></span></div>
            <div class="shell">
                <Sidebar/>
                <div class="main">
                    <Topbar/>
                    <main class="content">
                        {move || match ctx.page.get() {
                            Page::Dashboard => view! { <Dashboard/> }.into_any(),
                            Page::Tracker => view! { <TrackerPage/> }.into_any(),
                            Page::Daily => view! { <DailyPage/> }.into_any(),
                            Page::Quran => view! { <QuranPage/> }.into_any(),
                            Page::Astronomy => view! { <AstronomyPage/> }.into_any(),
                            Page::Settings => view! { <SettingsPage/> }.into_any(),
                            Page::About => view! { <AboutPage/> }.into_any(),
                        }}
                    </main>
                </div>
            </div>
            <ModalHost/>
            <ToastHost/>
        </div>
    }
}

fn live_reminders(ctx: Ctx, now: i64, today: CivilDate, _tz: i32) {
    let s = ctx.settings.get_untracked();
    if !s.notifications {
        return;
    }
    let (Some(lat), Some(lon)) = (s.lat, s.lon) else { return };
    let hijri = ctx.hijri.get_untracked().map(|h| h.date);
    let options = s.prayer_options(hijri.map(|h| h.month == 9).unwrap_or(false));
    let tz = bridge::tz_offset_for(today);
    let Ok(times) = prayer_core::prayer::calculate_prayer_times(today, lat, lon, tz, &options) else { return };
    let keys = ["fajr", "dhuhr", "asr", "maghrib", "isha"];
    let starts = [times.fajr, times.dhuhr, times.asr, times.maghrib, times.isha];
    let mut notify: Vec<(String, String, String)> = Vec::new();
    for i in 0..5 {
        let before = s.reminders[i] as i64;
        let target = starts[i] - before * 60_000;
        if now >= target && now < target + 1600 {
            let key = format!("{}:{}:{}", today.iso(), keys[i], before);
            notify.push((key, keys[i].to_string(), before.to_string()));
        }
    }
    if notify.is_empty() {
        return;
    }
    let mut sent: Vec<String> = bridge::storage_get(NOTIFY_KEY).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let desktop = bridge::bridge_is_tauri();
    for (key, prayer, before) in notify {
        if sent.iter().any(|x| x == &key) {
            continue;
        }
        sent.push(key);
        let name = prayer_name(&prayer, s.bn());
        let time_text = match prayer.as_str() {
            "fajr" => starts[0], "dhuhr" => starts[1], "asr" => starts[2], "maghrib" => starts[3], _ => starts[4],
        };
        let when = format_hm(time_text, tz, s.bn(), s.clock12);
        let body = if before == "0" {
            if s.bn() { format!("{} এর সময় হয়েছে · {}", name, when) } else { format!("{name} begins now · {when}") }
        } else if s.bn() {
            format!("{} মিনিট পরে {} · {}", localize_digits(&before, true), name, when)
        } else {
            format!("{name} in {before} minutes · {when}")
        };
        bridge::bridge_notify("Prayer Times", &body, desktop);
    }
    if sent.len() > 80 {
        let drain = sent.len() - 80;
        sent.drain(0..drain);
    }
    if let Ok(text) = serde_json::to_string(&sent) {
        bridge::storage_set(NOTIFY_KEY, &text);
    }
}

fn update_tray(ctx: Ctx, now: i64, tz: i32) {
    let s = ctx.settings.get_untracked();
    let (Some(lat), Some(lon)) = (s.lat, s.lon) else {
        bridge::bridge_set_tray_tooltip("Prayer Times 2.0.0");
        return;
    };
    let date = local_datetime(now, tz).date;
    let hijri = ctx.hijri.get_untracked().map(|h| h.date);
    let options = s.prayer_options(hijri.map(|h| h.month == 9).unwrap_or(false));
    let Ok(today) = build_schedule(date, lat, lon, tz, &options, hijri.as_ref()) else { return };
    let mut target = None;
    for row in &today.rows {
        if now < row.start {
            target = Some((row.name_en.clone(), row.name_bn.clone(), row.start));
            break;
        }
    }
    let (name_en, name_bn, target_ms) = match target {
        Some(v) => v,
        None => {
            let tomorrow = date.add_days(1);
            let next = build_schedule(tomorrow, lat, lon, bridge::tz_offset_for(tomorrow), &options, hijri.as_ref()).ok();
            match next {
                Some(t) => ("Fajr".to_string(), "ফজর".to_string(), t.times.fajr),
                None => return,
            }
        }
    };
    let remaining = (target_ms - now).max(0);
    let hours = remaining / 3_600_000;
    let minutes = (remaining % 3_600_000) / 60_000;
    let text = if s.bn() {
        format!("পরবর্তী {} · {} ঘ {} মি পরে", name_bn, localize_digits(&hours.to_string(), true), localize_digits(&minutes.to_string(), true))
    } else {
        format!("Next: {} in {}h {}m", name_en, hours, minutes)
    };
    bridge::bridge_set_tray_tooltip(&text);
}

#[component]
fn Sidebar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let item = move |page: Page, icon_name: &'static str, en: &'static str, bn_text: &'static str| {
        view! {
            <button class="nav-item" class:active=move || ctx.page.get() == page on:click=move |_| ctx.page.set(page)>
                <span class="nav-icon" inner_html=icon(icon_name)></span>
                <span>{move || if bn() { bn_text } else { en }}</span>
            </button>
        }
    };
    view! {
        <aside class="sidebar">
            <div class="brand">
                <div class="brand-mark" inner_html=include_str!("../assets/icon.svg")></div>
                <div class="brand-text"><strong>"Prayer Times"</strong><small>"Rust Edition · v2.0.0"</small></div>
            </div>
            <nav class="nav" aria-label="Main navigation">
                {item(Page::Dashboard, "dashboard", "Dashboard", "ড্যাশবোর্ড")}
                {item(Page::Tracker, "tracker", "Tracker", "ট্র্যাকার")}
                {item(Page::Daily, "daily", "Daily", "দৈনিক")}
                {item(Page::Quran, "quran", "Qur'an", "কুরআন")}
                {item(Page::Astronomy, "astro", "Astronomy", "জ্যোতির্বিজ্ঞান")}
                {item(Page::Settings, "settings", "Settings", "সেটিংস")}
                {item(Page::About, "about", "About", "সম্পর্কে")}
            </nav>
            <div class="sidebar-foot">
                <div class="local-badge"><span class="dot"></span>{move || tr(bn(), "Local-first · private", "লোকাল-ফার্স্ট · ব্যক্তিগত")}</div>
                <small>{move || tr(bn(), "DE442S ephemeris · offline prayer engine", "DE442S এফেমেরিস · অফলাইন নামাজ ইঞ্জিন")}</small>
            </div>
        </aside>
    }
}

#[component]
fn Topbar() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let title = move || match ctx.page.get() {
        Page::Dashboard => tr(bn(), "Dashboard", "ড্যাশবোর্ড"),
        Page::Tracker => tr(bn(), "Prayer Tracker", "নামাজ ট্র্যাকার"),
        Page::Daily => tr(bn(), "Daily Reflections", "দৈনিক স্মরণ"),
        Page::Quran => tr(bn(), "A Blessed Reminder", "একটি বরকতময় স্মরণ"),
        Page::Astronomy => tr(bn(), "Live Observatory", "সরাসরি মানমন্দির"),
        Page::Settings => tr(bn(), "Settings", "সেটিংস"),
        Page::About => tr(bn(), "About & Sources", "সম্পর্কে ও উৎস"),
    };
    let clock = move || format_hms(ctx.now.get(), ctx.tz.get(), bn());
    let place_text = move || {
        let s = ctx.settings.get();
        match (&s.place, s.lat, s.lon) {
            (Some(p), Some(lat), Some(lon)) => format!("{p} · {:.2}°, {:.2}°", lat, lon),
            (None, Some(lat), Some(lon)) => format!("{:.4}°, {:.4}°", lat, lon),
            _ => tr(bn(), "Location not set", "অবস্থান সেট করা হয়নি").to_string(),
        }
    };
    view! {
        <header class="topbar">
            <div class="topbar-title">
                <span class="eyebrow">{move || tr(bn(), "PRAYER TIMES · v2.0.0", "নামাজের সময় · v২.০.০")}</span>
                <h1>{title}</h1>
            </div>
            <div class="topbar-actions">
                <button class="chip clock-chip" title="Local device time" on:click=move |_| ctx.modal.set(Modal::Countdown)>
                    <span class="chip-dot"></span><time>{clock}</time>
                </button>
                <button class="chip location-chip" title="Saved prayer location" on:click=move |_| { ctx.page.set(Page::Settings); }>
                    <span class="nav-icon" inner_html=icon("location")></span><span>{place_text}</span>
                </button>
                <button class="icon-btn" title="Toggle fullscreen (F11)" on:click=move |_| bridge::bridge_fullscreen() inner_html=icon("fullscreen")></button>
                <button class="icon-btn" title=move || tr(bn(), "Keyboard shortcuts (?)", "কীবোর্ড শর্টকাট (?)") on:click=move |_| ctx.modal.set(Modal::Keyboard)>
                    <span class="key-glyph">"?"</span>
                </button>
            </div>
        </header>
    }
}

#[component]
fn ToastHost() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    view! {
        <Show when=move || ctx.toast.get().is_some()>
            <div class="toast" role="status">{move || ctx.toast.get().unwrap_or_default()}</div>
        </Show>
    }
}

#[component]
fn ModalHost() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let close = move |_| ctx.modal.set(Modal::None);
    view! {
        <Show when=move || ctx.modal.get() != Modal::None>
            <div class="modal-backdrop" on:click=close>
                <div class="modal" on:click=move |ev| ev.stop_propagation()>
                    {move || match ctx.modal.get() {
                        Modal::Guidance(key) => view! { <GuidanceModal key=key/> }.into_any(),
                        Modal::Countdown => view! { <CountdownModal/> }.into_any(),
                        Modal::Keyboard => view! { <KeyboardModal/> }.into_any(),
                        Modal::None => ().into_any(),
                    }}
                    <button class="modal-close" on:click=close aria-label="Close">"×"</button>
                </div>
            </div>
        </Show>
    }
}

#[component]
fn GuidanceModal(key: String) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <div class="modal-body guidance-modal">
            <span class="eyebrow">{move || tr(bn(), "PRAYER REFERENCE", "নামাজের নির্দেশিকা")}</span>
            <h2>{let key_title = key.clone(); move || prayer_name(&key_title, bn())}</h2>
            {move || {
                let content = ctx.content.get();
                let guidance = content.as_ref().and_then(|c| c.guidance(&key)).cloned();
                match guidance {
                    Some(g) => view! {
                        <div class="guidance-body">
                            <p class="guidance-rakahs">{if bn() { g.bn.clone() } else { g.rakahs.clone() }}</p>
                            <h3>{tr(bn(), "How to pray", "কীভাবে পড়বেন")}</h3>
                            <p>{if bn() { g.guide_bn.clone() } else { g.guide.clone() }}</p>
                            <h3>{tr(bn(), "Context", "প্রেক্ষাপট")}</h3>
                            <p>{if bn() { g.history_bn.clone() } else { g.history.clone() }}</p>
                            <p class="source-line">{tr(bn(), "Source: ", "উৎস: ")}{g.source}</p>
                        </div>
                    }.into_any(),
                    None => view! { <p class="muted">{tr(bn(), "This prayer reference is not available for this event.", "এই নামাজের নির্দেশিকা এখন পাওয়া যাচ্ছে না।")}</p> }.into_any(),
                }
            }}
        </div>
    }
}

fn next_prayer_info(sched: &DaySchedule, now: i64, _bn: bool) -> (String, String, String, i64, bool, Option<usize>) {
    // Returns (name_en, name_bn, guidance_key, target_ms, is_current, row_index)
    for (i, row) in sched.rows.iter().enumerate() {
        if now >= row.start && now < row.end {
            return (row.name_en.clone(), row.name_bn.clone(), row.guidance_key.clone(), row.end, true, Some(i));
        }
    }
    for (i, row) in sched.rows.iter().enumerate() {
        if now < row.start {
            return (row.name_en.clone(), row.name_bn.clone(), row.guidance_key.clone(), row.start, false, Some(i));
        }
    }
    ("Fajr".into(), "ফজর".into(), "fajr".into(), sched.next_fajr, false, None)
}

#[component]
fn CountdownModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <div class="modal-body countdown-modal">
            <span class="eyebrow">{move || tr(bn(), "COUNTDOWN", "কাউন্টডাউন")}</span>
            {move || {
                let now = ctx.now.get();
                let date = ctx.selected.get();
                let Some((sched, tz)) = current_schedule(ctx, date) else {
                    return view! { <p class="muted">{tr(bn(), "Set a location first.", "আগে অবস্থান সেট করুন।")}</p> }.into_any();
                };
                let (en, bn_name, key, target, current, _) = next_prayer_info(&sched, now, bn());
                let name = if bn() { bn_name } else { en };
                let diff = if current { target - now } else { (target - now).max(0) };
                let label = if current { tr(bn(), "TIME REMAINING", "বাকি সময়") } else { tr(bn(), "BEGINS IN", "শুরু হতে বাকি") };
                let target_text = format_hm(target, tz, bn(), ctx.settings.get().clock12);
                view! {
                    <div class="countdown-focus">
                        <h2>{name}</h2>
                        <p class="muted">{if current { tr(bn(), "This window ends at ", "এই ওয়াক্ত শেষ হবে ").to_string() } else { tr(bn(), "Begins at ", "শুরু হবে ").to_string() }}{target_text}</p>
                        <div class="countdown-big">{format_duration(diff, bn())}</div>
                        <div class="countdown-label">{label}</div>
                        <div class="countdown-actions">
                            <button class="btn secondary" on:click=move |_| ctx.modal.set(Modal::Guidance(key.clone()))>{move || tr(bn(), "Prayer guidance", "নামাজের নির্দেশিকা")}</button>
                            <button class="btn ghost" on:click=move |_| ctx.modal.set(Modal::None)>{move || tr(bn(), "Back", "ফিরে যান")}</button>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

#[component]
fn KeyboardModal() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let rows = [
        ("F11", "Toggle fullscreen", "ফুলস্ক্রিন চালু/বন্ধ"),
        ("Esc", "Close this panel", "এই প্যানেল বন্ধ করুন"),
        ("1 – 7", "Switch pages", "পাতা বদলান"),
        ("← →", "Previous or next day on the dashboard", "ড্যাশবোর্ডে আগের বা পরের দিন"),
        ("Home", "Go to today", "আজকের দিনে যান"),
        ("T", "Toggle theme mode (dark / light)", "থিম মোড বদলান"),
        ("?", "Show or hide these shortcuts", "এই শর্টকাট দেখান বা লুকান"),
        ("Enter / Space", "Activate the focused control", "ফোকাস করা নিয়ন্ত্রণ চালান"),
    ];
    view! {
        <div class="modal-body">
            <span class="eyebrow">{move || tr(bn(), "KEYBOARD", "কীবোর্ড")}</span>
            <h2>{move || tr(bn(), "Keyboard shortcuts", "কীবোর্ড শর্টকাট")}</h2>
            <dl class="shortcut-list">
                {rows.into_iter().map(|(k, en, bn_text)| view! { <div><dt>{k}</dt><dd>{move || if bn() { bn_text } else { en }}</dd></div> }).collect::<Vec<_>>()}
            </dl>
        </div>
    }
}

// ---------------------------------------------------------------------------
// Dashboard
// ---------------------------------------------------------------------------

#[component]
pub fn Dashboard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let has_location = move || ctx.settings.get().lat.is_some() && ctx.settings.get().lon.is_some();
    view! {
        <Show when=move || has_location() fallback=move || view! { <WelcomeCard/> }>
            <DashboardReady/>
        </Show>
    }
}

#[component]
fn WelcomeCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <div class="welcome-grid">
            <section class="card welcome-card">
                <span class="eyebrow">{move || tr(bn(), "WELCOME TO PRAYER TIMES 2.0.0", "নামাজের সময় ২.০.০-এ স্বাগতম")}</span>
                <h2>{move || tr(bn(), "A quiet place for prayer, astronomy and daily remembrance.", "নামাজ, জ্যোতির্বিজ্ঞান ও দৈনিক স্মরণের জন্য একটি শান্ত জায়গা।")}</h2>
                <p>{move || tr(bn(), "Everything is calculated on this device. Start by saving your location. No account, no automatic location detection and no tracking are used.", "সবকিছু এই ডিভাইসেই হিসাব হয়। শুরু করতে আপনার অবস্থান সংরক্ষণ করুন। কোনো অ্যাকাউন্ট, স্বয়ংক্রিয় অবস্থান শনাক্তকরণ বা ট্র্যাকিং নেই।")}</p>
                <ul class="welcome-list">
                    <li>{move || tr(bn(), "Accurate offline prayer times for 12 calculation methods", "১২টি হিসাব পদ্ধতিতে নির্ভুল অফলাইন নামাজের সময়")}</li>
                    <li>{move || tr(bn(), "Live observatory astrolabe from the bundled JPL DE442S ephemeris", "বান্ডল করা JPL DE442S এফেমেরিস থেকে সরাসরি মানমন্দির অ্যাস্ট্রোল্যাব")}</li>
                    <li>{move || tr(bn(), "Prayer tracker, weekly progress, Qur'an, daily reflections and weather", "নামাজ ট্র্যাকার, সাপ্তাহিক অগ্রগতি, কুরআন, দৈনিক স্মরণ ও আবহাওয়া")}</li>
                </ul>
                <div class="welcome-badges"><span class="badge">"Rust + WebAssembly"</span><span class="badge">"DE442S · JPL"</span><span class="badge">"Offline-first"</span></div>
            </section>
            <section class="card location-card"><LocationSetup/></section>
        </div>
    }
}

#[component]
fn DashboardReady() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();

    // Date navigation, preserved from the original daily view.
    let shift_day = move |days: i64| {
        let next = ctx.selected.get_untracked().add_days(days);
        ctx.selected.set(next);
    };
    let is_today = move || ctx.selected.get() == ctx.today.get();

    view! {
        <div class="dash">
            <section class="hero-grid">
                <AstrolabeCard/>
                <div class="hero-side">
                    <ClockCard/>
                    <NextPrayerCard/>
                    <WeatherCard/>
                </div>
            </section>

            <div class="date-nav card">
                <button class="btn ghost" on:click=move |_| shift_day(-1) title="Previous day">"‹"</button>
                <div class="date-nav-main">
                    <span class="eyebrow">{move || tr(bn(), "PRAYER DAY", "নামাজের দিন")}</span>
                    <strong>{move || format_gregorian(ctx.selected.get(), bn())}</strong>
                </div>
                <div class="date-nav-actions">
                    <button class="btn secondary small" class:active=is_today on:click=move |_| ctx.selected.set(ctx.today.get_untracked())>{move || tr(bn(), "Today", "আজ")}</button>
                    <button class="btn ghost" on:click=move |_| shift_day(1) title="Next day">"›"</button>
                </div>
            </div>

            <TimetableStrip/>
            <div class="two-col">
                <EventsCard/>
                <div class="side-stack">
                    <ProgressCard/>
                    <ReflectionCard/>
                </div>
            </div>
        </div>
    }
}

#[component]
pub fn AstrolabeCard(#[prop(optional)] large: bool) -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let rotation = RwSignal::new(0.0f64);
    let flip = RwSignal::new(false);
    let spinning = RwSignal::new(false);
    let dragging = RwSignal::new(false);
    let last_x = RwSignal::new(0.0f64);

    let label = move || {
        let snap = ctx.snapshot.get();
        let status = ctx.ephem.get();
        match (snap, status.status) {
            (Some(_), _) => tr(bn(), "LIVE · DE442S", "সরাসরি · DE442S").to_string(),
            (None, "error") => tr(bn(), "KERNEL UNAVAILABLE", "কার্নেল পাওয়া যায়নি").to_string(),
            _ => tr(bn(), "LOADING EPHEMERIS", "এফেমেরিস লোড হচ্ছে").to_string(),
        }
    };

    view! {
        <section class="card astro-card" class:large=large>
            <div class="card-head">
                <div>
                    <span class="eyebrow">{move || tr(bn(), "LIVE OBSERVATORY", "সরাসরি মানমন্দির")}</span>
                    <h2>{move || tr(bn(), "Astrolabe", "অ্যাস্ট্রোল্যাব")}</h2>
                </div>
                <div class="head-tools"><span class="live-pill"><span class="dot"></span>{label}</span></div>
            </div>
            <div class="astro-stage" tabindex="0" role="group" aria-label="Astrolabe: drag to rotate, double-click to reset"
                on:pointerdown=move |ev| { dragging.set(true); last_x.set(ev.client_x() as f64); }
                on:pointermove=move |ev| {
                    if dragging.get_untracked() {
                        let x = ev.client_x() as f64;
                        let dx = x - last_x.get_untracked();
                        last_x.set(x);
                        rotation.update(|r| *r = (*r + dx * 0.35) % 360.0);
                    }
                }
                on:pointerup=move |_| dragging.set(false)
                on:pointerleave=move |_| dragging.set(false)
                on:dblclick=move |_| { rotation.set(0.0); flip.set(false); spinning.set(false); }
                on:wheel=move |ev| { ev.prevent_default(); rotation.update(|r| *r = (*r + ev.delta_y() * 0.04) % 360.0); }
            >
                <div class="astro-transform" style=move || format!("transform: rotate({}deg) scaleX({});", rotation.get(), if flip.get() { -1.0 } else { 1.0 })>
                    <div class="astro-spin" class:spinning=move || spinning.get()
                        inner_html=move || {
                            let s = ctx.settings.get();
                            let snap = ctx.snapshot.get();
                            astrolabe_svg(snap.as_ref(), s.lat.unwrap_or(23.8103), s.lon.unwrap_or(90.4125), ctx.now.get(), bn())
                        }
                    ></div>
                </div>
            </div>
            <div class="astro-controls">
                <button class="tool-btn" class:pressed=move || spinning.get() on:click=move |_| spinning.update(|v| *v = !*v) title="Rotate the astrolabe">
                    <span class="tool-ico">"⟳"</span>{move || tr(bn(), "Rotate", "ঘোরান")}
                </button>
                <button class="tool-btn" class:pressed=move || flip.get() on:click=move |_| flip.update(|v| *v = !*v) title="Flip the astrolabe">
                    <span class="tool-ico">"⇋"</span>{move || tr(bn(), "Flip", "উল্টান")}
                </button>
                <button class="tool-btn" on:click=move |_| { rotation.set(0.0); flip.set(false); spinning.set(false); } title="Reset the instrument">
                    <span class="tool-ico">"⌂"</span>{move || tr(bn(), "Reset", "রিসেট")}
                </button>
                <span class="muted small astro-hint">{move || tr(bn(), "Drag to turn · double-click to reset", "ঘোরাতে টানুন · রিসেটে ডাবল-ক্লিক")}</span>
            </div>
            <div class="astro-readouts">
                {move || {
                    let snap = ctx.snapshot.get();
                    let tz = ctx.tz.get();
                    let b = bn();
                    match snap {
                        Some(s) => view! { <SkyReadouts snap=s tz=tz bn=b compact=true/> }.into_any(),
                        None => view! {
                            <div class="astro-empty">
                                <p>{move || tr(bn(), "The astrolabe is ready. The DE442S kernel loads from the app's own files and updates once every second.", "অ্যাস্ট্রোল্যাব প্রস্তুত। DE442S কার্নেল অ্যাপের নিজের ফাইল থেকে লোড হয় এবং প্রতি সেকেন্ডে হালনাগাদ হয়।")}</p>
                            </div>
                        }.into_any(),
                    }
                }}
            </div>
            <div class="astro-status">{move || ctx.ephem.get().message}</div>
        </section>
    }
}

#[component]
pub fn SkyReadouts(snap: SkySnapshot, tz: i32, bn: bool, compact: bool) -> impl IntoView {
    // tz kept for future local-time readouts; positions are geometric.
    let _ = tz;
    let item = move |label_en: &'static str, label_bn: &'static str, value: String, sub: String| {
        view! {
            <div class="readout">
                <span class="readout-label">{if bn { label_bn } else { label_en }}</span>
                <strong>{value}</strong>
                <small>{sub}</small>
            </div>
        }
    };
    let deg = |v: f64| localize_digits(&format!("{:.1}°", v), bn);
    let sun = &snap.sun;
    let moon = &snap.moon;
    view! {
        <div class="readouts-grid" class:compact=compact>
            {item("Sun altitude", "সূর্যের উচ্চতা", deg(sun.altitude), format!("{} · {}", compass(sun.azimuth, bn), deg(sun.azimuth)))}
            {item("Moon altitude", "চাঁদের উচ্চতা", deg(moon.altitude), format!("{} · {}", compass(moon.azimuth, bn), deg(moon.azimuth)))}
            {item("Moon phase", "চাঁদের কলা", localize_digits(&format!("{:.0}%", snap.phase.illumination * 100.0), bn), if snap.phase.waxing { if bn { "বর্ধমান".into() } else { "Waxing".into() } } else if bn { "ক্ষয়িষ্ণু".into() } else { "Waning".into() })}
            {item("Lunar age", "চন্দ্রবয়স", localize_digits(&format!("{:.1} d", snap.moon_age_days), bn), if bn { "সংযোগ থেকে".into() } else { "since conjunction".into() })}
        </div>
    }
}

#[component]
fn ClockCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let clock = move || format_hms(ctx.now.get(), ctx.tz.get(), bn());
    let note = move || {
        ctx.content.get().and_then(|c| {
            let h = ctx.hijri.get()?.date;
            c.note(&h).map(|n| if bn() { (n.bn.clone(), n.detail_bn.clone()) } else { (n.title.clone(), n.detail.clone()) })
        })
    };
    view! {
        <section class="card clock-card">
            <div class="clock-top">
                <div>
                    <span class="eyebrow">{move || tr(bn(), "LOCAL TIME", "স্থানীয় সময়")}</span>
                    <time class="big-clock">{clock}</time>
                </div>
                <div class="clock-date">
                    <strong>{move || format_gregorian(ctx.selected.get(), bn())}</strong>
                    <span class="hijri-line">{move || ctx.hijri.get().map(|h| format_hijri(&h.date, bn())).unwrap_or_default()}</span>
                    <small class="hijri-source">
                        {move || match ctx.hijri.get() {
                            Some(h) if h.crescent => tr(bn(), "Predicted by crescent visibility · DE442S / Odeh", "নতুন চাঁদ দেখার পূর্বাভাস · DE442S / ওদেহ").to_string(),
                            Some(_) => tr(bn(), "Umm al-Qura estimate · local sighting may differ", "উম্মুল কুরা অনুমান · স্থানীয় দেখায় পার্থক্য হতে পারে").to_string(),
                            None => String::new(),
                        }}
                    </small>
                </div>
            </div>
            {move || note().map(|(title, detail)| view! {
                <div class="occasion"><span class="occasion-mark"></span><div><strong>{title}</strong><p>{detail}</p></div></div>
            })}
            <div class="clock-foot">
                <span class="pill">{move || ctx.settings.get().place.clone().unwrap_or_else(|| tr(bn(), "Saved coordinates", "সংরক্ষিত স্থানাঙ্ক").to_string())}</span>
                <span class="muted small">{move || if bn() { "যন্ত্রের সময় অঞ্চল" } else { "Device time zone" }}</span>
            </div>
        </section>
    }
}

#[component]
fn NextPrayerCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <section class="card next-card">
            {move || {
                let now = ctx.now.get();
                let date = ctx.selected.get();
                let b = bn();
                let Some((sched, tz)) = current_schedule(ctx, date) else { return view! { <p class="muted">"…"</p> }.into_any() };
                let (en, bn_name, key, target, current, _) = next_prayer_info(&sched, now, b);
                let name = if b { bn_name } else { en };
                let diff = target - now;
                let target_text = format_hm(target, tz, b, ctx.settings.get().clock12);
                let label = if current { tr(b, "TIME LEFT", "বাকি সময়") } else { tr(b, "BEGINS IN", "শুরু হতে বাকি") };
                let meta = {
                    let s = ctx.settings.get();
                    let m = if b { get_method(&s.method).bn } else { get_method(&s.method).en };
                    let sc = if b { get_school(&s.school).bn } else { get_school(&s.school).en };
                    format!("{m} · {sc}")
                };
                view! {
                    <div class="next-head">
                        <div>
                            <span class="eyebrow">{if current { tr(b, "AVAILABLE NOW", "এখন পড়া যায়") } else { tr(b, "NEXT PRAYER", "পরবর্তী নামাজ") }}</span>
                            <button class="next-name" on:click=move |_| ctx.modal.set(Modal::Guidance(key.clone()))>{name}</button>
                            <div class="next-meta">{if current { format!("{} {}", tr(b, "Window ends", "ওয়াক্ত শেষ"), target_text) } else { format!("{} {}", tr(b, "Begins at", "শুরু"), target_text) }}</div>
                        </div>
                        <button class="countdown-pill" on:click=move |_| ctx.modal.set(Modal::Countdown) title="Open focused countdown">
                            <small>{label}</small>
                            <strong>{format_duration(diff.max(0), b)}</strong>
                        </button>
                    </div>
                    <div class="next-evidence">
                        <p>{move || {
                            if b { "প্রতিটি ওয়াক্ত তার নির্ধারিত সময়ে পড়ুন; কুরআন ও সহিহ হাদিসে নামাজের গুরুত্ব এসেছে।" } else { "Pray each prayer within its calculated window. The Qur'an and authentic hadith emphasise prayer at its appointed time." }
                        }}</p>
                    </div>
                    <div class="next-foot"><span class="status-dot"></span><span>{meta}</span></div>
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn WeatherCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let refresh = move |_| fetch_weather_for(ctx);
    view! {
        <section class="card weather-card">
            <div class="card-head slim">
                <div><span class="eyebrow">{move || tr(bn(), "LOCAL WEATHER", "স্থানীয় আবহাওয়া")}</span><h3>{move || tr(bn(), "Open-Meteo", "ওপেন-মেটেও")}</h3></div>
                <button class="icon-btn small" title="Refresh weather" on:click=refresh inner_html=icon("refresh")></button>
            </div>
            {move || {
                let state = ctx.weather.get();
                let s = ctx.settings.get();
                let b = bn();
                let unit = if s.temp_f { "°F" } else { "°C" };
                if state.loading && state.data.is_none() {
                    return view! { <p class="muted small">{tr(b, "Loading forecast…", "আবহাওয়া লোড হচ্ছে…")}</p> }.into_any();
                }
                match state.data {
                    Some(w) => {
                        let temp = localize_digits(&format!("{:.0}{}", w.temp_c, unit), b);
                        let feels = w.feels_c.map(|v| localize_digits(&format!("{:.0}{}", v, unit), b)).unwrap_or_default();
                        let high = w.high_c.map(|v| localize_digits(&format!("{:.0}{}", v, unit), b)).unwrap_or_else(|| "—".into());
                        let low = w.low_c.map(|v| localize_digits(&format!("{:.0}{}", v, unit), b)).unwrap_or_else(|| "—".into());
                        let hum_value = w.humidity.map(|v| localize_digits(&format!("{:.0}%", v), b)).unwrap_or_else(|| "—".into());
                        let wind_value = w.wind.map(|v| localize_digits(&format!("{:.0}", v), b)).unwrap_or_else(|| "—".into());
                        let aqi_value = w.aqi.map(|v| localize_digits(&format!("{:.0}", v), b)).unwrap_or_else(|| "—".into());
                        let feels_line = format!("{}{}", tr(b, "Feels like ", "অনুভূত "), feels);
                        let high_low = format!("{}{} · {}{}", tr(b, "High ", "সর্বোচ্চ "), high, tr(b, "Low ", "সর্বনিম্ন "), low);
                        let hum_line = format!("{} {}", tr(b, "Humidity", "আর্দ্রতা"), hum_value);
                        let wind_unit = if s.temp_f { "mph" } else { "km/h" };
                        let wind_line = format!("{} {} {}", tr(b, "Wind", "বাতাস"), wind_value, wind_unit);
                        let aqi_line = format!("AQI {}", aqi_value);
                        let summary = weather_text(w.code, b).to_string();
                        let hour_items = w.hours.iter().take(6).map(|(t, temp_c, code)| {
                            let label = localize_digits(t, b);
                            let value = localize_digits(&format!("{:.0}°", temp_c), b);
                            let wt = weather_text(*code, b).to_string();
                            view! { <div class="weather-hour" title=wt><small>{label}</small><strong>{value}</strong></div> }
                        }).collect::<Vec<_>>();
                        let hours_view = if hour_items.is_empty() { ().into_any() } else { view! { <div class="weather-hours">{hour_items}</div> }.into_any() };
                        view! {
                            <div class="weather-main">
                                <div class="weather-temp">{temp}</div>
                                <div class="weather-summary">
                                    <strong>{summary}</strong>
                                    <small>{feels_line}</small>
                                    <small>{high_low}</small>
                                </div>
                                <div class="weather-stats">
                                    <span>{hum_line}</span>
                                    <span>{wind_line}</span>
                                    <span>{aqi_line}</span>
                                </div>
                            </div>
                            {hours_view}
                        }.into_any()
                    }
                    None => view! {
                        <p class="muted small">{tr(b, "Weather is unavailable right now. Prayer times and the rest of the app still work offline. Forecasts use Open-Meteo and need internet only for this panel.", "এই মুহূর্তে আবহাওয়া পাওয়া যাচ্ছে না। নামাজের সময় ও বাকি অ্যাপ অফলাইনেই চলে। আবহাওয়ার জন্য শুধু এই প্যানেলের ইন্টারনেট দরকার।")}</p>
                    }.into_any(),
                }
            }}
        </section>
    }
}

#[component]
fn TimetableStrip() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <section class="timetable-wrap">
            <div class="section-head">
                <div><span class="eyebrow">{move || tr(bn(), "TODAY'S TIMETABLE", "আজকের সময়সূচি")}</span><h2>{move || tr(bn(), "Prayer times", "নামাজের সময়")}</h2></div>
                <span class="muted small">{move || {
                    let s = ctx.settings.get();
                    let m = if bn() { get_method(&s.method).bn } else { get_method(&s.method).en };
                    m.to_string()
                }}</span>
            </div>
            {move || {
                let date = ctx.selected.get();
                let b = bn();
                let now = ctx.now.get();
                let s = ctx.settings.get();
                let Some((sched, tz)) = current_schedule(ctx, date) else { return ().into_any() };
                let times = &sched.times;
                let items = [
                    ("fajr", times.fajr, sched.rows[0].start, sched.rows[0].end),
                    ("sunrise", times.sunrise, times.sunrise, times.sunrise + 20 * 60_000),
                    ("dhuhr", times.dhuhr, sched.rows[1].start, sched.rows[1].end),
                    ("asr", times.asr, sched.rows[2].start, sched.rows[2].end),
                    ("maghrib", times.maghrib, sched.rows[3].start, sched.rows[3].end),
                    ("isha", times.isha, sched.rows[4].start, sched.rows[4].end),
                ];
                let friday = sched.friday;
                let tiles = items.into_iter().map(|(key, time_ms, start, end)| {
                    let key_owned = key.to_string();
                    let label = if key == "dhuhr" && friday { prayer_name("jumuah", b) } else { prayer_name(key, b) };
                    let active = now >= start && now < end;
                    let past = now >= end;
                    let time_text = format_hm(time_ms, tz, b, s.clock12);
                    let note = if key == "sunrise" {
                        tr(b, "Sunrise · 20 min prohibited", "সূর্যোদয় · ২০ মিনিট নিষিদ্ধ").to_string()
                    } else if active {
                        tr(b, "Available now", "এখন পড়া যায়").to_string()
                    } else if past {
                        tr(b, "Ended", "শেষ হয়েছে").to_string()
                    } else {
                        tr(b, "Opens later", "পরে শুরু").to_string()
                    };
                    let guidance_key = key_owned.clone();
                    view! {
                        <button class="time-tile" class:active=active class:past=past class:sunrise-tile=key == "sunrise"
                            on:click=move |_| {
                                if guidance_key == "dhuhr" && friday { ctx.modal.set(Modal::Guidance("jumuah".into())); }
                                else { ctx.modal.set(Modal::Guidance(guidance_key.clone())); }
                            }>
                            <span class="time-name">{label}</span>
                            <strong class="time-value">{time_text}</strong>
                            <small>{note}</small>
                        </button>
                    }
                }).collect::<Vec<_>>();

                // Active prohibited interval notice.
                let mut notice = String::new();
                let intervals = prayer_core::prayer::prohibited_intervals(times);
                for (kind, start, end) in intervals {
                    if now >= start && now < end {
                        notice = match kind {
                            "sunrise" => tr(b, "Prohibited time · sunrise + 20 minutes. Do not offer voluntary prayer now.", "নিষিদ্ধ সময় · সূর্যোদয়ের পর ২০ মিনিট। এখন নফল নামাজ পড়বেন না।").to_string(),
                            "zawal" => tr(b, "Prohibited time · Zawal exclusion around solar noon.", "নিষিদ্ধ সময় · সৌর মধ্যাহ্নের জাওয়াল বিরতি।").to_string(),
                            _ => tr(b, "Prohibited time · last 15 minutes before sunset. Today's unprayed Asr may still be offered.", "নিষিদ্ধ সময় · সূর্যাস্তের আগের ১৫ মিনিট। আজকের অনাদায়ী আসর এখনও পড়া যায়।").to_string(),
                        };
                    }
                }
                let notice_view = if notice.is_empty() { ().into_any() } else {
                    view! { <div class="notice gold"><span class="notice-dot"></span>{notice}</div> }.into_any()
                };
                view! {
                    <div class="timetable-grid">{tiles}</div>
                    {notice_view}
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn EventsCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <section class="card events-card">
            <div class="card-head">
                <div><span class="eyebrow">{move || tr(bn(), "PRAYER EVENTS", "নামাজের ইভেন্ট")}</span><h2>{move || tr(bn(), "Available right now", "এখন যা পড়া যায়")}</h2></div>
                <span class="muted small">{move || tr(bn(), "Mark each part inside its window", "প্রতিটি অংশ ওয়াক্তের ভেতর টিক দিন")}</span>
            </div>
            <div class="events-list">
                {move || {
                    let date = ctx.selected.get();
                    let b = bn();
                    let now = ctx.now.get();
                    let today = ctx.today.get();
                    let s = ctx.settings.get();
                    let Some((sched, tz)) = current_schedule(ctx, date) else { return Vec::new() };
                    let history = ctx.history.get();
                    sched.rows.iter().map(|row| {
                        let row = row.clone();
                        let start = row.start;
                        let end = row.end;
                        let available = now >= start && now < end;
                        let ended = now >= end;
                        let can_tick = date == today && available;
                        let status = if available {
                            tr(b, "Available now", "এখন পড়া যায়").to_string()
                        } else if ended || date < today {
                            tr(b, "Window ended", "ওয়াক্ত শেষ").to_string()
                        } else {
                            format!("{} {}", tr(b, "Opens at", "শুরু"), format_hm(start, tz, b, s.clock12))
                        };
                        let time_range = format!("{} – {}", format_hm(start, tz, b, s.clock12), format_hm(end, tz, b, s.clock12));
                        let key_guidance = row.guidance_key.clone();
                        let name = if b { row.name_bn.clone() } else { row.name_en.clone() };
                        let parts = row.parts.iter().map(|part| {
                            let part = part.clone();
                            let done = is_done(&history, &date, &part.id);
                            let label = if b { part.label_bn.clone() } else { part.label_en.clone() };
                            let layer = part.layer;
                            let id = part.id.clone();
                            view! {
                                <button class="part-chip" class:done=done class:disabled=!can_tick title=if can_tick { tr(b, "Mark or correct this part", "এই অংশ টিক বা সংশোধন করুন") } else { tr(b, "Available only inside its window", "শুধু ওয়াক্তের ভেতর পাওয়া যায়") }
                                    disabled=!can_tick
                                    on:click=move |_| ctx.toggle_part(date, &id, layer, can_tick)>
                                    <span class="tick" style=format!("--tick-color: {}", layer.color())></span>
                                    <span class="part-label">{label}</span>
                                    {if layer == Layer::Fard { view! { <span class="fard-tag">{tr(b, "Fard", "ফরজ")}</span> }.into_any() } else { ().into_any() }}
                                </button>
                            }
                        }).collect::<Vec<_>>();
                        view! {
                            <article class="event-row" class:available=available class:dim=!available>
                                <div class="event-head">
                                    <button class="event-name" on:click=move |_| ctx.modal.set(Modal::Guidance(key_guidance.clone()))>
                                        <span class="event-time">{format_hm(start, tz, b, s.clock12)}</span>
                                        <strong>{name}</strong>
                                    </button>
                                    <div class="event-meta"><span>{time_range}</span><span class="event-status" class:live=available>{status}</span></div>
                                </div>
                                <div class="event-parts">{parts}</div>
                            </article>
                        }
                    }).collect::<Vec<_>>()
                }}
            </div>
            {move || {
                let date = ctx.selected.get();
                let b = bn();
                let now = ctx.now.get();
                let today = ctx.today.get();
                let s = ctx.settings.get();
                let Some((sched, tz)) = current_schedule(ctx, date) else { return ().into_any() };
                let history = ctx.history.get();
                let items = sched.voluntary.iter().map(|row| {
                    let row = row.clone();
                    let start = row.start;
                    let end = row.end;
                    let available = now >= start && now < end;
                    let ended = now >= end;
                    let can_tick = date == today && available;
                    let done = is_done(&history, &date, &row.key);
                    let label = if b { row.name_bn.clone() } else { row.name_en.clone() };
                    let part_label = if b { row.parts[0].label_bn.clone() } else { row.parts[0].label_en.clone() };
                    let layer = row.parts[0].layer;
                    let id = row.key.clone();
                    let guidance = row.guidance_key.clone();
                    let status = if available { tr(b, "Available now", "এখন পড়া যায়").to_string() } else if ended || date < today { tr(b, "Window ended", "ওয়াক্ত শেষ").to_string() } else { format!("{} {}", tr(b, "Opens at", "শুরু"), format_hm(start, tz, b, s.clock12)) };
                    view! {
                        <article class="event-row voluntary-row" class:available=available class:dim=!available>
                            <div class="event-head">
                                <button class="event-name" on:click=move |_| ctx.modal.set(Modal::Guidance(guidance.clone()))>
                                    <span class="event-time">{format_hm(start, tz, b, s.clock12)}</span>
                                    <strong>{label}</strong>
                                    {if row.seasonal { view! { <span class="season-tag">{tr(b, "Seasonal", "মৌসুমি")}</span> }.into_any() } else { ().into_any() }}
                                </button>
                                <div class="event-meta"><span>{part_label}</span><span class="event-status" class:live=available>{status}</span></div>
                            </div>
                            <div class="event-parts">
                                <button class="part-chip" class:done=done class:disabled=!can_tick disabled=!can_tick on:click=move |_| ctx.toggle_part(date, &id, layer, can_tick)>
                                    <span class="tick" style=format!("--tick-color: {}", layer.color())></span>
                                    <span class="part-label">{if can_tick { tr(b, "Mark complete", "সম্পন্ন হিসেবে টিক দিন") } else if done { tr(b, "Completed", "সম্পন্ন") } else { tr(b, "Not available now", "এখন পাওয়া যায় না") } }</span>
                                </button>
                            </div>
                        </article>
                    }
                }).collect::<Vec<_>>();
                if items.is_empty() { ().into_any() } else {
                    view! {
                        <div class="voluntary-head"><span class="eyebrow">{tr(b, "VOLUNTARY PRAYERS", "নফল নামাজ")}</span><span class="muted small">{tr(b, "Time-gated for this date", "এই তারিখের সময় অনুযায়ী")}</span></div>
                        <div class="events-list">{items}</div>
                    }.into_any()
                }
            }}
        </section>
    }
}

#[component]
pub fn ProgressRings(layers: Vec<crate::schedule::RingLayer>, size_class: &'static str) -> impl IntoView {
    let svg = progress_svg(&layers, false);
    view! { <div class=format!("rings-wrap {size_class}") inner_html=svg></div> }
}

#[component]
fn ProgressCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <section class="card progress-card">
            <div class="card-head">
                <div><span class="eyebrow">{move || tr(bn(), "TODAY'S PROGRESS", "আজকের অগ্রগতি")}</span><h2>{move || tr(bn(), "Your record", "আপনার রেকর্ড")}</h2></div>
                <button class="link-btn" on:click=move |_| ctx.page.set(Page::Tracker)>{move || tr(bn(), "Weekly view →", "সাপ্তাহিক ভিউ →")}</button>
            </div>
            {move || {
                let date = ctx.selected.get();
                let b = bn();
                let now = ctx.now.get();
                let s = ctx.settings.get();
                let history = ctx.history.get();
                let today = ctx.today.get();
                let Some((sched, tz)) = current_schedule(ctx, date) else { return ().into_any() };
                let layers = ring_layers(&sched, &history);
                let (fard, total_fard) = fard_done(&layers);
                let complete = all_done(&layers);
                let reflection = ctx.reflections.get().get((date.day_of_year() as usize) % 365).map(|r| if b { r.1.clone() } else { r.0.clone() }).unwrap_or_default();
                let status = day_status(&sched, ctx.hijri.get().map(|h| h.date).as_ref(), &layers, b, tz, now, &reflection, get_method(&s.method).shia || s.school == "jafari");
                let reward = if complete { Some(tr(b, "Great Job!", "অসাধারণ!")) } else if fard >= total_fard { Some(tr(b, "Good Job!", "চমৎকার!")) } else { None };
                let counts = [
                    (tr(b, "Fard centre", "ফরজ কেন্দ্র"), format!("{}/{}", fard, total_fard), "var(--fard)"),
                    (tr(b, "Sunnah ring", "সুন্নাত রিং"), format!("{}/{}", layers.get(1).map(|l| l.items.iter().filter(|(_, d)| *d).count()).unwrap_or(0), layers.get(1).map(|l| l.items.len()).unwrap_or(0)), "var(--sunnah)"),
                    (tr(b, "Nafl ring", "নফল রিং"), format!("{}/{}", layers.get(2).map(|l| l.items.iter().filter(|(_, d)| *d).count()).unwrap_or(0), layers.get(2).map(|l| l.items.len()).unwrap_or(0)), "var(--nafl)"),
                    (tr(b, "Voluntary ring", "স্বেচ্ছা রিং"), format!("{}/{}", layers.get(3).map(|l| l.items.iter().filter(|(_, d)| *d).count()).unwrap_or(0), layers.get(3).map(|l| l.items.len()).unwrap_or(0)), "var(--vol)"),
                ];
                let svg = progress_svg(&layers, true);
                view! {
                    <div class="progress-body">
                        <div class="rings-wrap large" inner_html=svg></div>
                        <div class="progress-info">
                            <div class="progress-status">{status}</div>
                            {reward.map(|r| view! { <div class="reward-badge"><span class="spark">{"✦"}</span>{r}</div> })}
                            <div class="legend">
                                {counts.into_iter().map(|(name, val, color)| view! {
                                    <div class="legend-row"><span class="legend-dot" style=format!("background:{color}")></span><span>{name}</span><strong>{val}</strong></div>
                                }).collect::<Vec<_>>()}
                            </div>
                            <div class="progress-foot">
                                <span class="pill">{if date == today { tr(b, "Today", "আজ") } else { tr(b, "Selected day", "নির্বাচিত দিন") }}</span>
                                <span class="muted small">{reflection}</span>
                            </div>
                        </div>
                    </div>
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn ReflectionCard() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    view! {
        <section class="card reflection-card">
            <div class="card-head slim">
                <div><span class="eyebrow">{move || tr(bn(), "DAILY REFLECTION", "দৈনিক স্মরণ")}</span><h3>{move || tr(bn(), "A quiet reminder", "একটি শান্ত স্মরণ")}</h3></div>
                <button class="link-btn" on:click=move |_| ctx.page.set(Page::Daily)>{move || tr(bn(), "More →", "আরও →")}</button>
            </div>
            {move || {
                let b = bn();
                let date = ctx.selected.get();
                let reflections = ctx.reflections.get();
                if reflections.is_empty() {
                    return view! { <p class="muted small">{tr(b, "Loading daily reflections…", "দৈনিক স্মরণ লোড হচ্ছে…")}</p> }.into_any();
                }
                let item = &reflections[(date.day_of_year() as usize) % reflections.len()];
                let text = if b { &item.1 } else { &item.0 };
                let source = source_label(&item.2, b);
                view! {
                    <blockquote class="reflection-quote">{"“"}{text.clone()}{"”"}</blockquote>
                    <cite>{source}</cite>
                }.into_any()
            }}
        </section>
    }
}

pub fn source_label(code: &str, bn: bool) -> String {
    if code.is_empty() {
        return if bn { "সাধারণ স্মরণ".into() } else { "General reminder".into() };
    }
    if code.starts_with('Q') {
        return if bn { format!("কুরআন {}", localize_digits(&code[1..], true)) } else { format!("Qur'an {}", &code[1..]) };
    }
    let en = match code {
        "B" => "Sahih al-Bukhari", "M" => "Sahih Muslim", "BM" => "Bukhari & Muslim", "T" => "Jami' at-Tirmidhi",
        "N" => "Sunan an-Nasa'i", "ADT" => "Abu Dawud & Tirmidhi", "TN" => "Tirmidhi & Nasa'i", "ADN" => "Abu Dawud & Nasa'i",
        _ => "Hadith collection",
    };
    let bn_text = match code {
        "B" => "সহিহ বুখারি", "M" => "সহিহ মুসলিম", "BM" => "বুখারি ও মুসলিম", "T" => "জামি আত-তিরমিজি",
        "N" => "সুনান আন-নাসাই", "ADT" => "আবু দাউদ ও তিরমিজি", "TN" => "তিরমিজি ও নাসাই", "ADN" => "আবু দাউদ ও নাসাই",
        _ => "হাদিস সংকলন",
    };
    if bn { bn_text.into() } else { en.into() }
}
