//! Secondary pages: location picker, weekly tracker and daily reflections.

use std::collections::HashMap;

use leptos::prelude::*;

use prayer_core::civil::CivilDate;
use prayer_core::format::{
    format_gregorian, format_hijri, localize_digits, WEEKDAYS_BN, WEEKDAYS_EN,
};
use prayer_core::location::{nearest_place, parse_coordinates, search_places};
use prayer_core::prayer::method;

use crate::app::{current_schedule, icon};
use crate::astro::{mini_day_svg, progress_svg};
use crate::bridge;
use crate::i18n::{prayer_name, tr};
use crate::schedule::{
    all_done, build_schedule, day_status, fard_done, ring_layers, week_start, week_stats,
};
use crate::state::{self, ensure_towns, Ctx, Page, Persisted};

pub use crate::views2::{AboutPage, AstronomyPage, QuranPage, SettingsPage};

// ---------------------------------------------------------------------------
// Location setup (welcome screen and Settings)
// ---------------------------------------------------------------------------

#[component]
pub fn LocationSetup() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let saved = ctx.settings.get_untracked();
    let lat_in = RwSignal::new(saved.lat.map(|v| format!("{:.5}", v)).unwrap_or_default());
    let lon_in = RwSignal::new(saved.lon.map(|v| format!("{:.5}", v)).unwrap_or_default());
    let link = RwSignal::new(String::new());
    let search = RwSignal::new(String::new());
    let status = RwSignal::new(String::new());

    let use_link = move |_| {
        let text = link.get_untracked();
        let b = bn();
        if text.trim().is_empty() {
            status.set(tr(b, "Paste a map link or a latitude, longitude pair first.", "আগে একটি ম্যাপ লিংক বা অক্ষাংশ, দ্রাঘিমাংশ দিন।").to_string());
            return;
        }
        match parse_coordinates(&text) {
            Ok((lat, lon)) => {
                lat_in.set(format!("{:.5}", lat));
                lon_in.set(format!("{:.5}", lon));
                status.set(tr(b, "Coordinates read from the link. Press Save location to apply them.", "লিংক থেকে স্থানাঙ্ক পড়া হয়েছে। প্রয়োগ করতে অবস্থান সংরক্ষণ করুন চাপুন।").to_string());
            }
            Err(error) => status.set(format!("{} {}", tr(b, "Could not read coordinates:", "স্থানাঙ্ক পড়া যায়নি:"), error)),
        }
    };

    let save = move |_| {
        let b = bn();
        let lat_text = lat_in.get_untracked().trim().replace(',', ".");
        let lon_text = lon_in.get_untracked().trim().replace(',', ".");
        let lat = lat_text.parse::<f64>();
        let lon = lon_text.parse::<f64>();
        match (lat, lon) {
            (Ok(lat), Ok(lon)) if lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0 => {
                ctx.add_place(lat, lon, None);
                let found = state::with_towns(|places| nearest_place(places, lat, lon).cloned()).flatten();
                if let Some(p) = found {
                    let label = format!("{}, {}", p.name, p.country);
                    ctx.settings.update(|s| s.place = Some(label.clone()));
                    ctx.persist();
                    status.set(format!("{} {}", tr(b, "Location saved:", "অবস্থান সংরক্ষিত:"), label));
                } else {
                    ensure_towns(ctx);
                    status.set(tr(b, "Location saved. The nearest town name will fill in when the place list is ready.", "অবস্থান সংরক্ষিত। স্থানের তালিকা প্রস্তুত হলে নিকটতম শহরের নাম বসে যাবে।").to_string());
                }
            }
            _ => status.set(tr(b, "Enter a valid latitude (-90 to 90) and longitude (-180 to 180).", "সঠিক অক্ষাংশ (-৯০ থেকে ৯০) ও দ্রাঘিমাংশ (-১৮০ থেকে ১৮০) দিন।").to_string()),
        }
    };

    let on_search = move |ev| {
        let value = event_target_value(&ev);
        search.set(value.clone());
        if value.trim().chars().count() >= 2 {
            ensure_towns(ctx);
        }
    };

    let maps_href = move || {
        let s = ctx.settings.get();
        match (s.lat, s.lon) {
            (Some(lat), Some(lon)) => format!("https://www.google.com/maps/search/?api=1&query={lat:.5},{lon:.5}"),
            _ => "https://www.google.com/maps".to_string(),
        }
    };
    let confirm_place = move |lat: f64, lon: f64, label: String| {
        lat_in.set(format!("{:.5}", lat));
        lon_in.set(format!("{:.5}", lon));
        ctx.add_place(lat, lon, Some(label.clone()));
        status.set(format!("{} {}", tr(bn(), "Location saved:", "অবস্থান সংরক্ষিত:"), label));
        search.set(String::new());
    };

    view! {
        <div class="location-setup">
            <div class="card-head slim">
                <div>
                    <span class="eyebrow">{move || tr(bn(), "PRAYER LOCATION", "নামাজের অবস্থান")}</span>
                    <h2>{move || tr(bn(), "Where are you praying?", "আপনি কোথায় নামাজ পড়ছেন?")}</h2>
                </div>
            </div>
            {move || {
                let s = ctx.settings.get();
                let b = bn();
                match (s.lat, s.lon) {
                    (Some(lat), Some(lon)) => view! {
                        <div class="saved-location">
                            <span class="saved-pin" inner_html=icon("location")></span>
                            <div><strong>{s.place.clone().unwrap_or_else(|| tr(b, "Saved coordinates", "সংরক্ষিত স্থানাঙ্ক").to_string())}</strong><small>{format!("{:.5}°, {:.5}°", lat, lon)}</small></div>
                        </div>
                    }.into_any(),
                    _ => view! { <p class="muted small">{tr(b, "No location is saved yet. Search for a town below, or enter coordinates or a map link.", "এখনও কোনো অবস্থান সংরক্ষিত নেই। নিচে শহর খুঁজুন, অথবা স্থানাঙ্ক বা ম্যাপ লিংক দিন।")}</p> }.into_any(),
                }
            }}

            <div class="field">
                <label for="place-search">{move || tr(bn(), "Search a town or city", "শহর বা নগর খুঁজুন")}</label>
                <input id="place-search" type="search" autocomplete="off" placeholder=move || tr(bn(), "Start typing a place name…", "স্থানের নাম লিখতে শুরু করুন…")
                    prop:value=move || search.get() on:input=on_search />
            </div>
            {move || {
                let b = bn();
                let q = search.get();
                let ready = ctx.towns_ready.get();
                let loading = ctx.towns_loading.get();
                let error = ctx.towns_error.get();
                if q.trim().chars().count() < 2 {
                    return view! { <p class="muted small">{tr(b, "The offline place list has about 30,000 towns and cities. Names come from GeoNames.", "অফলাইন স্থান তালিকায় প্রায় ৩০,০০০ শহর ও নগর আছে। নাম GeoNames থেকে নেওয়া।")}</p> }.into_any();
                }
                if !ready {
                    return match (loading, error) {
                        (_, Some(e)) => view! { <p class="muted small">{tr(b, "The place list could not be loaded: ", "স্থানের তালিকা লোড হয়নি: ")}{e}</p> }.into_any(),
                        _ => view! { <p class="muted small">{tr(b, "Loading the offline place list…", "অফলাইন স্থান তালিকা লোড হচ্ছে…")}</p> }.into_any(),
                    };
                }
                let hits: Vec<prayer_core::location::Place> = state::with_towns(|places| search_places(places, &q, 8).into_iter().cloned().collect()).unwrap_or_default();
                if hits.is_empty() {
                    return view! { <p class="muted small">{tr(b, "No place matched. Try a shorter spelling or enter the coordinates below.", "কোনো স্থান মেলেনি। সংক্ষিপ্ত বানান চেষ্টা করুন বা নিচে স্থানাঙ্ক দিন।")}</p> }.into_any();
                }
                view! {
                    <div class="place-results">
                        {hits.into_iter().map(|p| {
                            let name = p.name.clone();
                            let country = p.country.clone();
                            let meta = format!("{}, {} · {:.2}°, {:.2}°", p.name, p.country, p.lat, p.lon);
                            let lat = p.lat;
                            let lon = p.lon;
                            let label = format!("{}, {}", name, country);
                            let sub = format!("{} · {}", country, localize_digits(&format!("{:.2}°, {:.2}°", lat, lon), b));
                            view! {
                                <button class="place-result" on:click=move |_| confirm_place(lat, lon, label.clone())>
                                    <span class="result-ico" inner_html=icon("location")></span>
                                    <span class="result-text"><strong>{name}</strong><small>{sub}</small></span>
                                    <span class="result-add">{tr(b, "Use", "নিন")}</span>
                                </button>
                            }
                        }).collect::<Vec<_>>()}
                    </div>
                }.into_any()
            }}

            <div class="grid-2">
                <div class="field">
                    <label for="lat-input">{move || tr(bn(), "Latitude", "অক্ষাংশ")}</label>
                    <input id="lat-input" type="text" inputmode="decimal" placeholder="23.8103" prop:value=move || lat_in.get() on:input=move |ev| lat_in.set(event_target_value(&ev)) />
                </div>
                <div class="field">
                    <label for="lon-input">{move || tr(bn(), "Longitude", "দ্রাঘিমাংশ")}</label>
                    <input id="lon-input" type="text" inputmode="decimal" placeholder="90.4125" prop:value=move || lon_in.get() on:input=move |ev| lon_in.set(event_target_value(&ev)) />
                </div>
            </div>
            <div class="row-actions">
                <button class="btn primary" on:click=save>{move || tr(bn(), "Save location", "অবস্থান সংরক্ষণ")}</button>
                <a class="btn ghost" href=maps_href target="_blank" rel="noopener noreferrer">
                    <span class="nav-icon" inner_html=icon("location")></span>{move || tr(bn(), "Open Google Maps", "গুগল ম্যাপ খুলুন")}
                </a>
            </div>

            <div class="field">
                <label for="map-link">{move || tr(bn(), "Or paste a map link / coordinates", "অথবা ম্যাপ লিংক / স্থানাঙ্ক দিন")}</label>
                <div class="input-row">
                    <input id="map-link" type="text" placeholder="23.8103, 90.4125  ·  https://www.google.com/maps/@23.8103,90.4125,15z"
                        prop:value=move || link.get() on:input=move |ev| link.set(event_target_value(&ev)) />
                    <button class="btn secondary" on:click=use_link>{move || tr(bn(), "Read link", "লিংক পড়ুন")}</button>
                </div>
                <small class="hint">{move || tr(bn(), "Short links (maps.app.goo.gl/…) do not contain coordinates. Open the link and copy the full address bar URL, or use town search.", "সংক্ষিপ্ত লিংকে (maps.app.goo.gl/…) স্থানাঙ্ক থাকে না। লিংক খুলে ঠিকানার সম্পূর্ণ URL কপি করুন, অথবা শহর অনুসন্ধান ব্যবহার করুন।")}</small>
            </div>
            <p class="status-line" role="status">{move || status.get()}</p>
        </div>
    }
}

// ---------------------------------------------------------------------------
// Weekly tracker
// ---------------------------------------------------------------------------

fn short_day(date: CivilDate, bn: bool) -> &'static str {
    let en = ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"];
    let bn_text = ["শনি", "রবি", "সোম", "মঙ্গল", "বুধ", "বৃহঃ", "শুক্র"];
    let i = date.weekday_sat0() as usize;
    if bn { bn_text[i] } else { en[i] }
}

fn weekday_name(date: CivilDate, bn: bool) -> &'static str {
    let i = date.weekday_mon0() as usize;
    if bn { WEEKDAYS_BN[i] } else { WEEKDAYS_EN[i] }
}

#[component]
pub fn TrackerPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let anchor = RwSignal::new(ctx.today.get_untracked());
    let shift_week = move |delta: i64| anchor.update(|d| *d = d.add_days(delta));
    let has_location = move || ctx.settings.get().lat.is_some() && ctx.settings.get().lon.is_some();

    let export_history = move |_| {
        let data = Persisted { version: prayer_core::VERSION.to_string(), settings: ctx.settings.get_untracked(), history: ctx.history.get_untracked() };
        let text = serde_json::to_string_pretty(&data).unwrap_or_default();
        let file = format!("prayer-times-history-{}.json", ctx.today.get_untracked().iso());
        bridge::bridge_download(&file, &text);
        ctx.toast.set(Some(tr(bn(), "History exported as a JSON backup.", "ইতিহাস JSON ব্যাকআপ হিসেবে রপ্তানি হয়েছে।").to_string()));
    };

    let reset_history = move |_| {
        let ok = web_sys::window()
            .and_then(|w| w.confirm_with_message("Clear all saved prayer progress? This cannot be undone.").ok())
            .unwrap_or(false);
        if ok {
            ctx.history.set(HashMap::new());
            ctx.persist();
            ctx.toast.set(Some(tr(bn(), "Prayer history was cleared.", "নামাজের ইতিহাস মুছে ফেলা হয়েছে।").to_string()));
        }
    };

    view! {
        <div class="page-stack">
            <section class="card tracker-hero">
                <div class="card-head">
                    <div>
                        <span class="eyebrow">{move || tr(bn(), "WEEKLY TRACKER", "সাপ্তাহিক ট্র্যাকার")}</span>
                        <h2>{move || tr(bn(), "Your prayer week", "আপনার নামাজের সপ্তাহ")}</h2>
                        <p class="sub">{move || tr(bn(), "Seven local days from Saturday to Friday. Five Fard cells make one day; 35 Fard make a complete week.", "শনিবার থেকে শুক্রবার — সাতটি স্থানীয় দিন। প্রতিদিন পাঁচটি ফরজ; পূর্ণ সপ্তাহে ৩৫টি ফরজ।")}</p>
                    </div>
                    <div class="week-nav">
                        <button class="btn ghost" on:click=move |_| shift_week(-7) aria-label="Previous week">"‹"</button>
                        <button class="btn secondary small" on:click=move |_| anchor.set(ctx.today.get_untracked())>{move || tr(bn(), "This week", "এই সপ্তাহ")}</button>
                        <button class="btn ghost" on:click=move |_| shift_week(7) aria-label="Next week">"›"</button>
                    </div>
                </div>
                {move || {
                    let b = bn();
                    let start = week_start(anchor.get());
                    let end = start.add_days(6);
                    view! {
                        <div class="week-range">
                            <span class="pill">{format_gregorian(start, b)}</span>
                            <span class="range-dash">"→"</span>
                            <span class="pill gold">{format_gregorian(end, b)}</span>
                        </div>
                    }
                }}
            </section>

            {move || {
                if !has_location() {
                    return view! {
                        <section class="card empty-card">
                            <span class="eyebrow">{tr(bn(), "LOCATION NEEDED", "অবস্থান প্রয়োজন")}</span>
                            <h2>{tr(bn(), "Save your location to build the weekly grid", "সাপ্তাহিক গ্রিড তৈরি করতে অবস্থান সংরক্ষণ করুন")}</h2>
                            <p class="muted">{tr(bn(), "The tracker uses the same prayer windows as the dashboard. Your ticks stay on this device.", "ট্র্যাকার ড্যাশবোর্ডের মতো একই ওয়াক্ত ব্যবহার করে। আপনার টিক এই ডিভাইসেই থাকে।")}</p>
                            <button class="btn primary" on:click=move |_| ctx.page.set(Page::Settings)>{tr(bn(), "Open Settings", "সেটিংস খুলুন")}</button>
                        </section>
                    }.into_any();
                }
                let b = bn();
                let s = ctx.settings.get();
                let (Some(lat), Some(lon)) = (s.lat, s.lon) else { return ().into_any() };
                let today = ctx.today.get();
                let start = week_start(anchor.get());
                let history = ctx.history.get();
                let options = s.prayer_options(false);
                let tz_fn = |d: CivilDate| bridge::tz_offset_for(d);
                let days = week_stats(start, lat, lon, &tz_fn, &options, &history);
                let total_fard: usize = days.iter().map(|d| d.fard.iter().filter(|x| **x).count()).sum();
                let perfect_days = days.iter().filter(|d| d.fard.len() >= 5 && d.fard.iter().all(|x| *x)).count();
                let (sn_done, sn_total, nf_done, nf_total, vl_done, vl_total) = days.iter().fold((0, 0, 0, 0, 0, 0), |acc, d| (
                    acc.0 + d.sunnah_done, acc.1 + d.sunnah_total, acc.2 + d.nafl_done, acc.3 + d.nafl_total, acc.4 + d.vol_done, acc.5 + d.vol_total,
                ));
                // Current streak of complete Fard days, ending today or yesterday.
                let fard_complete = |date: CivilDate| -> bool {
                    build_schedule(date, lat, lon, bridge::tz_offset_for(date), &options, None)
                        .map(|sc| fard_done(&ring_layers(&sc, &history)).0 >= 5)
                        .unwrap_or(false)
                };
                let mut streak = 0usize;
                let mut cursor = if fard_complete(today) { today } else { today.add_days(-1) };
                for _ in 0..400 {
                    if fard_complete(cursor) { streak += 1; cursor = cursor.add_days(-1); } else { break; }
                }
                let selected_date = ctx.selected.get();
                let selected_summary = current_schedule(ctx, selected_date).map(|(sched, tz)| {
                    let layers = ring_layers(&sched, &history);
                    let (fard, fard_total) = fard_done(&layers);
                    let status = day_status(&sched, ctx.hijri.get().map(|h| h.date).as_ref(), &layers, b, tz, ctx.now.get(), "", method(&s.method).shia || s.school == "jafari");
                    (sched, layers, fard, fard_total, status, tz)
                });
                let grid = days.iter().cloned().map(|d| {
                    let date = d.date;
                    let is_today = date == today;
                    let is_selected = date == selected_date;
                    let is_future = date > today;
                    let fard_count = d.fard.iter().filter(|x| **x).count();
                    let svg = mini_day_svg(&d);
                    let fard_dots = d.fard.iter().take(5).map(|done| view! { <i class="fard-dot" class:on=*done></i> }).collect::<Vec<_>>();
                    let day_en = format_gregorian(date, false);
                    let day_bn = format_gregorian(date, true);
                    view! {
                        <button class="week-day" class:today=is_today class:selected=is_selected class:future=is_future
                            on:click=move |_| ctx.selected.set(date)
                            title=move || if bn() { day_bn.clone() } else { day_en.clone() }>
                            <span class="week-day-name">{short_day(date, b)}</span>
                            <small class="week-day-date">{localize_digits(&format!("{:02}/{:02}", date.day, date.month), b)}</small>
                            <div class="mini-ring" inner_html=svg></div>
                            <div class="fard-dots">{fard_dots}</div>
                            <strong class="week-fard">{localize_digits(&format!("{}/5", fard_count), b)}</strong>
                            <span class="week-layers">{localize_digits(&format!("{}/{} · {}/{} · {}/{}", d.sunnah_done, d.sunnah_total, d.nafl_done, d.nafl_total, d.vol_done, d.vol_total), b)}</span>
                        </button>
                    }
                }).collect::<Vec<_>>();
                let weeks_label = format!("{}/35", localize_digits(&total_fard.to_string(), b));
                view! {
                    <div class="page-stack">
                        <div class="stat-row">
                            <div class="stat-card"><span class="eyebrow">{tr(b, "FARD THIS WEEK", "এই সপ্তাহের ফরজ")}</span><strong>{weeks_label}</strong><small>{localize_digits(&format!("{} / 7", perfect_days), b)}" " {tr(b, "complete days", "পূর্ণ দিন")}</small></div>
                            <div class="stat-card accent"><span class="eyebrow">{tr(b, "CURRENT FARD STREAK", "বর্তমান ফরজ ধারা")}</span><strong>{localize_digits(&streak.to_string(), b)}</strong><small>{tr(b, "consecutive days with all five Fard", "টানা দিন, পাঁচ ওয়াক্ত ফরজসহ")}</small></div>
                            <div class="stat-card"><span class="eyebrow">{tr(b, "SUNNAH · NAFL · VOLUNTARY", "সুন্নাত · নফল · স্বেচ্ছা")}</span><strong>{localize_digits(&format!("{}/{}", sn_done, sn_total), b)}</strong><small>{localize_digits(&format!("{}/{}", nf_done, nf_total), b)}" · "{localize_digits(&format!("{}/{}", vl_done, vl_total), b)}</small></div>
                        </div>

                        <section class="card week-card">
                            <div class="week-grid">{grid}</div>
                            <p class="muted small week-hint">{tr(b, "Tap a day to see its rings below. Ticking is available on the dashboard only inside each prayer's window.", "দিনে চাপ দিলে নিচে তার রিং দেখা যাবে। টিক শুধু ড্যাশবোর্ডে প্রতিটি ওয়াক্তের ভেতর দেওয়া যায়।")}</p>
                        </section>

                        <div class="two-col">
                            <section class="card tracker-detail">
                                <div class="card-head slim">
                                    <div>
                                        <span class="eyebrow">{tr(b, "SELECTED DAY", "নির্বাচিত দিন")}</span>
                                        <h3>{format_gregorian(selected_date, b)}</h3>
                                    </div>
                                    <button class="link-btn" on:click=move |_| ctx.page.set(Page::Dashboard)>{tr(b, "Open on dashboard →", "ড্যাশবোর্ডে খুলুন →")}</button>
                                </div>
                                {match selected_summary {
                                    Some((_sched, layers, fard, fard_total, status, _tz)) => {
                                        let svg = progress_svg(&layers, true);
                                        let complete = all_done(&layers);
                                        let reward = if complete { Some(tr(b, "Great Job!", "অসাধারণ!")) } else if fard >= fard_total { Some(tr(b, "Good Job!", "চমৎকার!")) } else { None };
                                        let rows = layers.iter().skip(1).map(|l| {
                                            let done = l.items.iter().filter(|(_, d)| *d).count();
                                            let total = l.items.len();
                                            let name = l.layer.name(b);
                                            let color = l.layer.color();
                                            view! {
                                                <div class="legend-row">
                                                    <span class="legend-dot" style=format!("background:{color}")></span>
                                                    <span>{name}</span>
                                                    <strong>{localize_digits(&format!("{}/{}", done, total), b)}</strong>
                                                </div>
                                            }
                                        }).collect::<Vec<_>>();
                                        view! {
                                            <div class="progress-body">
                                                <div class="rings-wrap large" inner_html=svg></div>
                                                <div class="progress-info">
                                                    <div class="progress-status">{status}</div>
                                                    {reward.map(|r| view! { <div class="reward-badge"><span class="spark">"✦"</span>{r}</div> })}
                                                    <div class="legend">
                                                        <div class="legend-row"><span class="legend-dot" style="background:var(--fard)"></span><span>{tr(b, "Fard centre", "ফরজ কেন্দ্র")}</span><strong>{localize_digits(&format!("{}/{}", fard, fard_total), b)}</strong></div>
                                                        {rows}
                                                    </div>
                                                </div>
                                            </div>
                                        }.into_any()
                                    }
                                    None => view! { <p class="muted">{tr(b, "No timetable is available for this day.", "এই দিনের সময়সূচি পাওয়া যাচ্ছে না।")}</p> }.into_any(),
                                }}
                            </section>

                            <section class="card history-card">
                                <div class="card-head slim">
                                    <div><span class="eyebrow">{tr(b, "RECENT RECORD", "সাম্প্রতিক রেকর্ড")}</span><h3>{tr(b, "Saved days", "সংরক্ষিত দিন")}</h3></div>
                                    <div class="row-actions">
                                        <button class="btn secondary small" on:click=export_history>{tr(b, "Export", "রপ্তানি")}</button>
                                        <button class="btn ghost small danger" on:click=reset_history>{tr(b, "Reset", "রিসেট")}</button>
                                    </div>
                                </div>
                                {move || {
                                    let b = bn();
                                    let history = ctx.history.get();
                                    let mut dates: Vec<(CivilDate, usize)> = history.iter().filter_map(|(k, v)| {
                                        let d = CivilDate::parse_iso(k)?;
                                        if v.is_empty() { None } else { Some((d, v.len())) }
                                    }).collect();
                                    dates.sort_by(|a, c| c.0.cmp(&a.0));
                                    dates.truncate(12);
                                    if dates.is_empty() {
                                        return view! { <p class="muted small">{tr(b, "No progress is saved yet. Mark a prayer part on the dashboard to begin.", "এখনও কোনো অগ্রগতি সংরক্ষিত নেই। শুরু করতে ড্যাশবোর্ডে নামাজের একটি অংশ টিক দিন।")}</p> }.into_any();
                                    }
                                    let rows = dates.iter().map(|(d, count)| {
                                        let date = *d;
                                        let list = history.get(&date.iso()).cloned().unwrap_or_default();
                                        let chips = list.iter().take(8).map(|id| {
                                            let label = pretty_part(id, b);
                                            view! { <span class="history-chip">{label}</span> }
                                        }).collect::<Vec<_>>();
                                        view! {
                                            <button class="history-row" on:click=move |_| ctx.selected.set(date)>
                                                <span class="history-date"><strong>{format_gregorian(date, b)}</strong><small>{localize_digits(&count.to_string(), b)}" " {tr(b, "parts", "অংশ")}</small></span>
                                                <span class="history-chips">{chips}</span>
                                            </button>
                                        }
                                    }).collect::<Vec<_>>();
                                    view! { <div class="history-list">{rows}</div> }.into_any()
                                }}
                            </section>
                        </div>
                    </div>
                }.into_any()
            }}
        </div>
    }
}

fn pretty_part(id: &str, bn: bool) -> String {
    let (prefix, suffix) = id.split_once(':').unwrap_or(("", id));
    let row = if prefix.is_empty() { id } else { prefix };
    let base = prayer_name(row, bn).to_string();
    if prefix.is_empty() {
        return base;
    }
    let tail_bn = match suffix {
        "sunnah" | "sunnah_before" => " · সুন্নাত",
        "sunnah_after" => " · সুন্নাত (পরে)",
        "fard" => " · ফরজ",
        "nafl" => " · নফল",
        _ => "",
    };
    let tail_en = match suffix {
        "sunnah" | "sunnah_before" => " · Sunnah",
        "sunnah_after" => " · Sunnah after",
        "fard" => " · Fard",
        "nafl" => " · Nafl",
        _ => "",
    };
    format!("{}{}", base, if bn { tail_bn } else { tail_en })
}

// ---------------------------------------------------------------------------
// Daily reflections, history and revelation records
// ---------------------------------------------------------------------------

#[component]
pub fn DailyPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let offset = RwSignal::new(0i32);

    view! {
        <div class="page-stack">
            <section class="card reflection-feature">
                <div class="card-head">
                    <div>
                        <span class="eyebrow">{move || tr(bn(), "DAILY REFLECTION", "দৈনিক স্মরণ")}</span>
                        <h2>{move || tr(bn(), "A quiet reminder for the day", "দিনের জন্য একটি শান্ত স্মরণ")}</h2>
                    </div>
                    <div class="pager">
                        <button class="btn ghost small" on:click=move |_| offset.update(|o| *o -= 1) aria-label="Previous reflection">"‹"</button>
                        <button class="btn ghost small" on:click=move |_| offset.set(0)>{move || tr(bn(), "Today", "আজ")}</button>
                        <button class="btn ghost small" on:click=move |_| offset.update(|o| *o += 1) aria-label="Next reflection">"›"</button>
                    </div>
                </div>
                {move || {
                    let b = bn();
                    let list = ctx.reflections.get();
                    if list.is_empty() {
                        return view! { <p class="muted">{tr(b, "Loading reflections…", "স্মরণ লোড হচ্ছে…")}</p> }.into_any();
                    }
                    let n = list.len() as i32;
                    let day = ctx.selected.get().day_of_year() as i32;
                    let idx = (((day + offset.get()) % n + n) % n) as usize;
                    let item = &list[idx];
                    let text = if b { &item.1 } else { &item.0 };
                    let source = crate::app::source_label(&item.2, b);
                    view! {
                        <div class="reflection-body">
                            <div class="quote-mark" aria-hidden="true">"“"</div>
                            <blockquote class="reflection-quote big">{"“"}{text.clone()}{"”"}</blockquote>
                            <div class="reflection-foot">
                                <cite>{source}</cite>
                                <span class="muted small">{localize_digits(&format!("{} / {}", idx + 1, list.len()), b)}" · "{format_gregorian(ctx.selected.get(), b)}</span>
                            </div>
                        </div>
                    }.into_any()
                }}
                <p class="muted small disclaimer">{move || tr(bn(), "Reflections are selected by civil date. Translations of Qur'anic verses are shown with the daily reading; hadith wording is a short reminder, not a full scholarly reference.", "স্মরণগুলো বেসামরিক তারিখ অনুযায়ী নির্বাচিত। কুরআনের আয়াতের অনুবাদ দৈনিক পাঠে দেখা যায়; হাদিসের কথাগুলো সংক্ষিপ্ত স্মরণ, পূর্ণ গবেষণামূলক রেফারেন্স নয়।")}</p>
            </section>

            {move || {
                let b = bn();
                let Some(h) = ctx.hijri.get().map(|v| v.date) else {
                    return view! {
                        <section class="card empty-card">
                            <span class="eyebrow">{tr(b, "HIJRI DATE", "হিজরি তারিখ")}</span>
                            <h2>{tr(b, "Save a location to see this Hijri day", "এই হিজরি দিন দেখতে অবস্থান সংরক্ষণ করুন")}</h2>
                            <p class="muted">{tr(b, "The daily history and Qur'an reading follow the predicted Hijri date of your saved place.", "দৈনিক ইতিহাস ও কুরআন পাঠ আপনার সংরক্ষিত স্থানের পূর্বাভাসিত হিজরি তারিখ অনুসরণ করে।")}</p>
                            <button class="btn primary" on:click=move |_| ctx.page.set(Page::Settings)>{tr(b, "Open Settings", "সেটিংস খুলুন")}</button>
                        </section>
                    }.into_any();
                };
                let content = ctx.content.get();
                let hijri_text = format_hijri(&h, b);
                let source_note = match ctx.hijri.get() {
                    Some(v) if v.crescent => tr(b, "Predicted by crescent visibility · DE442S / Odeh", "নতুন চাঁদ দেখার পূর্বাভাস · DE442S / ওদেহ"),
                    _ => tr(b, "Umm al-Qura estimate", "উম্মুল কুরা অনুমান"),
                };
                let Some(c) = content else {
                    return view! { <section class="card"><p class="muted">{tr(b, "Loading history and revelation records…", "ইতিহাস ও অবতরণের বিবরণ লোড হচ্ছে…")}</p></section> }.into_any();
                };

                let note = c.note(&h).map(|n| {
                    let (title, detail) = if b { (n.bn.clone(), n.detail_bn.clone()) } else { (n.title.clone(), n.detail.clone()) };
                    view! { <div class="occasion"><span class="occasion-mark"></span><div><strong>{title}</strong><p>{detail}</p></div></div> }
                });

                let exact: Vec<&crate::data::HistoryEvent> = c.islamic_history_events.iter().filter(|e| e.month == h.month && e.day == Some(h.day)).collect();
                let month_events: Vec<&crate::data::HistoryEvent> = {
                    let mut list: Vec<&crate::data::HistoryEvent> = c.islamic_history_events.iter().filter(|e| e.month == h.month && e.day != Some(h.day)).collect();
                    list.sort_by_key(|e| e.day.unwrap_or(0));
                    list.truncate(4);
                    list
                };
                let history_view = if exact.is_empty() {
                    let nearby = month_events.into_iter().map(|e| {
                        let (title, detail, label) = if b { (e.bn.clone(), e.detail_bn.clone(), e.date_label_bn.clone()) } else { (e.title.clone(), e.detail.clone(), e.date_label.clone()) };
                        view! {
                            <article class="history-event">
                                <div class="history-event-head"><span class="day-badge">{e.day.map(|d| localize_digits(&d.to_string(), b)).unwrap_or_else(|| "·".to_string())}</span><div><strong>{title}</strong><small>{label}</small></div></div>
                                <p>{detail}</p>
                                <small class="source-line">{e.source.clone()}</small>
                            </article>
                        }
                    }).collect::<Vec<_>>();
                    view! {
                        <p class="muted small">{tr(b, "No specific event is recorded for this exact Hijri day in the bundled collection.", "সংযুক্ত সংকলনে এই নির্দিষ্ট হিজরি দিনের কোনো আলাদা ঘটনা নেই।")}</p>
                        {if nearby.is_empty() { ().into_any() } else { view! { <div class="eyebrow spaced">{tr(b, "ELSEWHERE IN THIS MONTH", "এই মাসের অন্য দিনগুলোতে")}</div><div class="history-events">{nearby}</div> }.into_any() }}
                    }.into_any()
                } else {
                    let items = exact.iter().map(|e| {
                        let (title, detail, label) = if b { (e.bn.clone(), e.detail_bn.clone(), e.date_label_bn.clone()) } else { (e.title.clone(), e.detail.clone(), e.date_label.clone()) };
                        view! {
                            <article class="history-event">
                                <div class="history-event-head"><span class="day-badge">{e.day.map(|d| localize_digits(&d.to_string(), b)).unwrap_or_else(|| "·".to_string())}</span><div><strong>{title}</strong><small>{label}</small></div></div>
                                <p>{detail}</p>
                                <small class="source-line">{e.source.clone()}</small>
                            </article>
                        }
                    }).collect::<Vec<_>>();
                    view! { <div class="history-events">{items}</div> }.into_any()
                };

                let revelations: Vec<&crate::data::Revelation> = c.quran_revelation_records.iter().filter(|r| r.month == h.month || r.months.contains(&h.month)).collect();
                let rev_view = if revelations.is_empty() {
                    view! { <p class="muted small">{tr(b, "No revelation record is tied to this Hijri month in the bundled collection.", "সংযুক্ত সংকলনে এই হিজরি মাসের সঙ্গে যুক্ত কোনো অবতরণ-বিবরণ নেই।")}</p> }.into_any()
                } else {
                    let cards = revelations.into_iter().map(|r| {
                        let title = if b { r.title_bn.clone() } else { r.title.clone() };
                        let context = if b { r.context_bn.clone() } else { r.context.clone() };
                        let translation = if b { r.verse.translation_bn.clone() } else { r.verse.translation.clone() };
                        let suggestion = if b { r.suggestion_bn.clone() } else { r.suggestion.clone() };
                        view! {
                            <article class="revelation-card">
                                <span class="eyebrow">{tr(b, "QUR'AN REVELATION RECORD", "কুরআন অবতরণের বিবরণ")}</span>
                                <h4>{title}</h4>
                                <p class="muted small">{context}</p>
                                <p class="arabic">{r.verse.arabic.clone()}</p>
                                <p class="translation">"“"{translation}"”"</p>
                                <small class="ref-line">{r.verse.reference.clone()}</small>
                                <p class="suggestion">{suggestion}</p>
                                <small class="source-line">{r.source.clone()}</small>
                            </article>
                        }
                    }).collect::<Vec<_>>();
                    view! { <div class="revelation-list">{cards}</div> }.into_any()
                };

                view! {
                    <div class="page-stack">
                        <section class="card hijri-banner">
                            <div class="hijri-banner-main">
                                <span class="eyebrow">{tr(b, "SELECTED HIJRI DAY", "নির্বাচিত হিজরি দিন")}</span>
                                <h2>{hijri_text}</h2>
                                <small class="hijri-source">{source_note}</small>
                            </div>
                            <div class="hijri-banner-side">
                                <span class="pill">{format_gregorian(ctx.selected.get(), b)}</span>
                                {note}
                            </div>
                        </section>
                        <div class="two-col">
                            <section class="card daily-card">
                                <div class="card-head slim"><div><span class="eyebrow">{tr(b, "ISLAMIC HISTORY", "ইসলামের ইতিহাস")}</span><h3>{tr(b, "This day in the Hijri calendar", "হিজরি পঞ্জিকায় আজকের দিন")}</h3></div></div>
                                {history_view}
                            </section>
                            <section class="card daily-card">
                                <div class="card-head slim"><div><span class="eyebrow">{tr(b, "QUR'AN REVELATION", "কুরআন অবতরণ")}</span><h3>{tr(b, "Records for this Hijri month", "এই হিজরি মাসের বিবরণ")}</h3></div></div>
                                {rev_view}
                            </section>
                        </div>
                        <section class="card note-card">
                            <div class="card-head slim"><div><span class="eyebrow">{tr(b, "ABOUT THE HIJRI DATE", "হিজরি তারিখ সম্পর্কে")}</span><h3>{tr(b, "How this date is chosen", "এই তারিখ কীভাবে নির্ধারিত হয়")}</h3></div></div>
                            <p class="muted">{move || tr(bn(),
                                "The predicted Hijri date is calculated on this device from DE442S Sun and Moon positions with the Odeh crescent-visibility criterion at your saved latitude and longitude. Beyond 66.56° N or S, where the crescent test does not apply, the tabular estimate is used. Local moon sighting can differ by one day; use the Hijri adjustment in Settings if your mosque follows a different date.",
                                "পূর্বাভাসিত হিজরি তারিখ এই ডিভাইসেই DE442S অনুসারে সূর্য ও চাঁদের অবস্থান এবং ওদেহ চাঁদ-দেখার মানদণ্ড দিয়ে আপনার সংরক্ষিত অক্ষাংশ ও দ্রাঘিমাংশে হিসাব করা হয়। ৬৬.৫৬° উত্তর বা দক্ষিণের বেশি অঞ্চলে, যেখানে এই মানদণ্ড প্রযোজ্য নয়, সারণিভিত্তিক অনুমান ব্যবহৃত হয়। স্থানীয় চাঁদ দেখায় এক দিন পার্থক্য হতে পারে; আপনার মসজিদ ভিন্ন তারিখ অনুসরণ করলে সেটিংসে হিজরি সমন্বয় ব্যবহার করুন।")}</p>
                        </section>
                    </div>
                }.into_any()
            }}
        </div>
    }
}
