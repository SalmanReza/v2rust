//! Qur'an reader, live observatory page, settings and about page.

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

use prayer_core::civil::CivilDate;
use prayer_core::ephemeris::NAIF_MOON;
use prayer_core::format::{format_gregorian, format_hm, format_hijri, localize_digits};
use prayer_core::prayer::{HIGH_LATITUDE_RULES, METHODS, SCHOOLS};

use crate::app::{icon, update_settings, AstrolabeCard};
use crate::bridge;
use crate::data::{Passages, QuranData, SectionTitles};
use crate::i18n::{theme_by_name, tr, FONTS, THEMES};
use crate::state::{self, Ctx, Page, Persisted, Settings, NOTIFY_KEY};
use crate::views::LocationSetup;

const QURAN_READ_KEY: &str = "prayer_times_rust_v2_quran_read";

fn input_value(ev: &web_sys::Event) -> String {
    let target = ev.target();
    if let Some(el) = target.as_ref().and_then(|t| t.clone().dyn_into::<web_sys::HtmlInputElement>().ok()) {
        return el.value();
    }
    if let Some(el) = target.and_then(|t| t.dyn_into::<web_sys::HtmlSelectElement>().ok()) {
        return el.value();
    }
    String::new()
}

fn is_checked(ev: &web_sys::Event) -> bool {
    ev.target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        .map(|i| i.checked())
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Qur'an reader
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum QMode {
    Portion,
    Surahs,
    Juz,
    Search,
    Reader,
}

fn load_read_map() -> HashMap<String, Vec<usize>> {
    bridge::storage_get(QURAN_READ_KEY)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_read_map(map: &HashMap<String, Vec<usize>>) {
    if let Ok(text) = serde_json::to_string(map) {
        bridge::storage_set(QURAN_READ_KEY, &text);
    }
}

fn portion_range_ref(quran: &QuranData, from: usize, to: usize, bn: bool) -> String {
    if from >= to || quran.surahs.is_empty() {
        return String::new();
    }
    let (sa_idx, ay_a, _) = quran.locate(from);
    let (sb_idx, ay_b, _) = quran.locate(to.saturating_sub(1).max(from));
    let sa = &quran.surahs[sa_idx];
    let sb = &quran.surahs[sb_idx];
    let d = |n: u32| localize_digits(&n.to_string(), bn);
    let name_a = if bn { &sa.bn } else { &sa.en };
    let name_b = if bn { &sb.bn } else { &sb.en };
    if sa_idx == sb_idx {
        if ay_a == ay_b {
            format!("{} {}:{}", name_a, d(sa.n), d(ay_a))
        } else {
            format!("{} {}:{}-{}", name_a, d(sa.n), d(ay_a), d(ay_b))
        }
    } else {
        format!("{} {}:{} - {} {}:{}", name_a, d(sa.n), d(ay_a), name_b, d(sb.n), d(ay_b))
    }
}

fn render_portion(
    quran: &QuranData,
    passages: &Passages,
    sections: &SectionTitles,
    juz_list: &[usize],
    bn: bool,
    read: &[usize],
    toggle: Arc<dyn Fn(usize) + Send + Sync>,
    copy_notify: Arc<dyn Fn(String) + Send + Sync>,
) -> AnyView {
    let (from, to) = passages.juz_day_range(juz_list);
    let total = to.saturating_sub(from);
    if total == 0 || quran.surahs.is_empty() {
        return view! { <p class="muted">{tr(bn, "This portion is not available.", "এই অংশটি পাওয়া যাচ্ছে না।")}</p> }.into_any();
    }
    let mut read_count = 0usize;
    let mut cards: Vec<AnyView> = Vec::with_capacity(total);
    for idx in from..to {
        let (vfrom, vto) = passages.passage_verses(idx);
        if vfrom >= vto {
            continue;
        }
        let is_read = read.contains(&idx);
        if is_read {
            read_count += 1;
        }
        let sec_k = passages.section_at(vfrom);
        let section_title = if bn {
            sections.bn.get(sec_k).cloned().unwrap_or_default()
        } else {
            sections.en.get(sec_k).cloned().unwrap_or_default()
        };
        let ref_label = portion_range_ref(quran, vfrom, vto, bn);
        let mut copy_text = format!("{}\n\n", ref_label);
        let verses = (vfrom..vto).map(|vi| {
            let (si, ayah, _) = quran.locate(vi);
            let surah = &quran.surahs[si];
            let num = localize_digits(&ayah.to_string(), bn);
            let text = quran.verse(vi, bn).to_string();
            let sname = if bn { &surah.bn } else { &surah.en };
            let snum = localize_digits(&surah.n.to_string(), bn);
            copy_text.push_str(&format!("{} {}:{} — {}\n", sname, snum, num, text));
            view! {
                <div class="verse-row">
                    <span class="verse-num">{num}</span>
                    <p>{text}</p>
                </div>
            }
        }).collect::<Vec<_>>();

        let idx_toggle = idx;
        let toggle_c = toggle.clone();
        let text_c = copy_text.clone();
        let copy_c = copy_notify.clone();
        let sec_no = localize_digits(&(sec_k + 1).to_string(), bn);
        let passage_no = localize_digits(&(idx + 1).to_string(), bn);
        let read_label = if is_read {
            tr(bn, "Read ✓", "পঠিত ✓").to_string()
        } else {
            tr(bn, "Mark as read", "পঠিত হিসেবে টিক দিন").to_string()
        };
        cards.push(
            view! {
                <article class="passage-card" class:read=is_read>
                    <header class="passage-head">
                        <div class="passage-title">
                            <span class="eyebrow">{tr(bn, "SECTION", "অংশ")}" "{sec_no}" · "{tr(bn, "PASSAGE", "প্যাসেজ")}" "{passage_no}</span>
                            <h4>{section_title}</h4>
                            <span class="passage-ref">{ref_label}</span>
                        </div>
                        <div class="passage-actions">
                            <button class="btn ghost small" on:click=move |_| copy_c(text_c.clone()) title=tr(bn, "Copy translation", "অনুবাদ কপি করুন")>{tr(bn, "Copy", "কপি")}</button>
                            <button class="btn secondary small" class:done=is_read on:click=move |_| toggle_c(idx_toggle)>{read_label}</button>
                        </div>
                    </header>
                    <div class="passage-verses">{verses}</div>
                </article>
            }
            .into_any(),
        );
    }
    let left = total.saturating_sub(read_count);
    let progress = if bn {
        format!("{} / {} প্যাসেজ পঠিত · {} বাকি", localize_digits(&read_count.to_string(), true), localize_digits(&total.to_string(), true), localize_digits(&left.to_string(), true))
    } else {
        format!("{} of {} passages read · {} left", read_count, total, left)
    };
    let bar_width = if total > 0 { format!("{}%", read_count * 100 / total) } else { "0%".to_string() };
    view! {
        <div class="portion">
            <div class="portion-progress">
                <span>{progress}</span>
                <div class="bar"><i style=format!("width:{bar_width}")></i></div>
            </div>
            <div class="passages">{cards}</div>
        </div>
    }.into_any()
}

#[component]
pub fn QuranPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let mode = RwSignal::new(QMode::Portion);
    let active_juz = RwSignal::new(1usize);
    let surah_idx = RwSignal::new(0usize);
    let surah_filter = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let focus_verse = RwSignal::new(None::<usize>);
    let read_map = RwSignal::new(load_read_map());

    // Jump the Juz selector to today's Hijri day when it becomes available.
    let last_hijri = RwSignal::new(0u32);
    Effect::new(move |_| {
        if let Some(h) = ctx.hijri.get() {
            if last_hijri.get_untracked() != h.date.day {
                last_hijri.set(h.date.day);
                active_juz.set(h.date.day.clamp(1, 30) as usize);
            }
        }
    });

    let make_toggle = move |key: String| -> Arc<dyn Fn(usize) + Send + Sync> {
        Arc::new(move |idx: usize| {
            read_map.update(|map| {
                let list = map.entry(key.clone()).or_default();
                if let Some(pos) = list.iter().position(|x| *x == idx) {
                    list.remove(pos);
                } else {
                    list.push(idx);
                    list.sort();
                }
            });
            save_read_map(&read_map.get_untracked());
        })
    };
    let copy_notify = Arc::new(move |text: String| {
        bridge::bridge_copy(&text);
        ctx.toast.set(Some(tr(bn(), "Copied to clipboard.", "ক্লিপবোর্ডে কপি হয়েছে।").to_string()));
    });

    let tabs = [
        (QMode::Portion, "Today's portion", "আজকের অংশ"),
        (QMode::Surahs, "Surahs", "সূরা"),
        (QMode::Juz, "Juz' 1–30", "পারা ১–৩০"),
        (QMode::Search, "Search", "খুঁজুন"),
    ];

    view! {
        <div class="page-stack">
            <section class="card quran-hero">
                <div class="card-head">
                    <div>
                        <span class="eyebrow">{move || tr(bn(), "A BLESSED REMINDER", "একটি বরকতময় স্মরণ")}</span>
                        <h2>{move || tr(bn(), "Read the Qur'an, one day at a time", "দিনে একটু একটু করে কুরআন পড়ুন")}</h2>
                        <p class="sub">{move || tr(bn(), "Translation only, stored offline: Saheeh International (English) and Muhiuddin Khan (Bangla). Passages follow the 556 ruku' sections and the 30 juz' of the Tanzil Quran Metadata.", "শুধু অনুবাদ, অফলাইনে সংরক্ষিত: সাহিহ ইন্টারন্যাশনাল (ইংরেজি) ও মুহিউদ্দিন খান (বাংলা)। অংশগুলো তাঞ্জিল কুরআন মেটাডেটার ৫৫৬টি রুকু ও ৩০ পারা অনুসরণ করে।")}</p>
                    </div>
                </div>
                <div class="tabs" role="tablist">
                    {tabs.into_iter().map(|(m, en, bn_text)| {
                        let active = move || {
                            let cur = mode.get();
                            cur == m || (m == QMode::Surahs && cur == QMode::Reader)
                        };
                        view! {
                            <button class="tab" class:active=active role="tab" on:click=move |_| mode.set(m)>{move || if bn() { bn_text } else { en }}</button>
                        }
                    }).collect::<Vec<_>>()}
                </div>
            </section>

            {move || {
                let b = bn();
                let Some(quran) = ctx.quran.get() else {
                    return view! { <section class="card"><p class="muted">{tr(b, "Loading the Qur'an text…", "কুরআনের পাঠ লোড হচ্ছে…")}</p></section> }.into_any();
                };
                let Some(passages) = ctx.passages.get() else {
                    return view! { <section class="card"><p class="muted">{tr(b, "Loading passage metadata…", "অংশের তথ্য লোড হচ্ছে…")}</p></section> }.into_any();
                };
                let Some(sections) = ctx.sections.get() else {
                    return view! { <section class="card"><p class="muted">{tr(b, "Loading section titles…", "অংশের শিরোনাম লোড হচ্ছে…")}</p></section> }.into_any();
                };
                match mode.get() {
                    QMode::Portion => {
                        let Some(h) = ctx.hijri.get().map(|v| v.date) else {
                            return view! {
                                <section class="card empty-card">
                                    <span class="eyebrow">{tr(b, "HIJRI DAY NEEDED", "হিজরি দিন প্রয়োজন")}</span>
                                    <h2>{tr(b, "Save your location to see today's portion", "আজকের অংশ দেখতে অবস্থান সংরক্ষণ করুন")}</h2>
                                    <p class="muted">{tr(b, "Each Hijri day of the month reads one Juz'. Day 29 reads Juz' 29 and 30 together in a 29-day month.", "মাসের প্রতিটি হিজরি দিনে একটি পারা পড়া হয়। ২৯ দিনের মাসে ২৯ তারিখে ২৯ ও ৩০ পারা একসাথে পড়া হয়।")}</p>
                                    <button class="btn primary" on:click=move |_| ctx.page.set(Page::Settings)>{tr(b, "Open Settings", "সেটিংস খুলুন")}</button>
                                </section>
                            }.into_any();
                        };
                        let month_len = ctx.hijri.get().and_then(|v| v.month_len).unwrap_or(30);
                        let juzs = Passages::juz_for_day(h.day, month_len);
                        let key = format!("{}-{:02}-{:02}", h.year, h.month, h.day);
                        let read = read_map.get().get(&key).cloned().unwrap_or_default();
                        let juz_num = juzs.first().copied().unwrap_or(1);
                        let juz_label = juzs.iter().map(|j| localize_digits(&j.to_string(), b)).collect::<Vec<_>>().join(" + ");
                        let toggle = make_toggle(key.clone());
                        let body = render_portion(&quran, &passages, &sections, &juzs, b, &read, toggle, copy_notify.clone());
                        view! {
                            <section class="card portion-card">
                                <div class="card-head slim">
                                    <div>
                                        <span class="eyebrow">{tr(b, "TODAY'S PORTION", "আজকের অংশ")}</span>
                                        <h3>{tr(b, "Juz' ", "পারা ")}{juz_label}" · "{format_hijri(&h, b)}</h3>
                                        <small class="muted">{tr(b, "Read one Juz' each Hijri day. Progress is saved for this Hijri date on this device.", "প্রতিদিন একটি পারা পড়ুন। অগ্রগতি এই ডিভাইসে এই হিজরি তারিখের জন্য সংরক্ষিত থাকে।")}</small>
                                    </div>
                                    <span class="pill">{format!("Juz' {}", localize_digits(&juz_num.to_string(), b))}</span>
                                </div>
                                {body}
                            </section>
                        }.into_any()
                    }
                    QMode::Surahs => {
                        let filter = surah_filter.get().trim().to_lowercase();
                        let list = quran.surahs.iter().enumerate().filter(|(_, s)| {
                            filter.is_empty()
                                || s.en.to_lowercase().contains(&filter)
                                || s.bn.contains(&filter)
                                || s.meaning.to_lowercase().contains(&filter)
                                || s.n.to_string() == filter
                        }).map(|(i, s)| {
                            let n = s.n;
                            let en = s.en.clone();
                            let bn_name = s.bn.clone();
                            let meaning = s.meaning.clone();
                            let count = s.c;
                            view! {
                                <button class="surah-card" on:click=move |_| { surah_idx.set(i); focus_verse.set(None); mode.set(QMode::Reader); }>
                                    <span class="surah-num">{localize_digits(&n.to_string(), b)}</span>
                                    <span class="surah-info">
                                        <strong>{if b { bn_name.clone() } else { en.clone() }}</strong>
                                        <small>{format!("{}{} · {} {}", if b { en.clone() } else { en.clone() }, if meaning == en { String::new() } else { format!(" · {}", meaning) }, localize_digits(&count.to_string(), b), tr(b, "verses", "আয়াত"))}</small>
                                    </span>
                                    <span class="surah-go">"→"</span>
                                </button>
                            }
                        }).collect::<Vec<_>>();
                        let empty = list.is_empty();
                        view! {
                            <section class="card surah-list-card">
                                <div class="card-head slim">
                                    <div><span class="eyebrow">{tr(b, "114 SURAHS", "১১৪টি সূরা")}</span><h3>{tr(b, "Choose a surah", "একটি সূরা বাছুন")}</h3></div>
                                    <div class="field inline-field">
                                        <input type="search" autocomplete="off" placeholder=tr(b, "Filter by name or number…", "নাম বা নম্বর দিয়ে ছাঁকুন…")
                                            prop:value=move || surah_filter.get() on:input=move |ev| surah_filter.set(input_value(&ev)) />
                                    </div>
                                </div>
                                {if empty { view! { <p class="muted">{tr(b, "No surah matched that filter.", "এই ছাঁকনিতে কোনো সূরা মেলেনি।")}</p> }.into_any() } else { view! { <div class="surah-grid">{list}</div> }.into_any() }}
                            </section>
                        }.into_any()
                    }
                    QMode::Reader => {
                        let idx = surah_idx.get().min(quran.surahs.len().saturating_sub(1));
                        let Some(s_ref) = quran.surahs.get(idx) else {
                            return view! { <section class="card"><p class="muted">{tr(b, "No surah selected.", "কোনো সূরা নির্বাচিত নয়।")}</p></section> }.into_any();
                        };
                        let s = s_ref.clone();
                        let from = s.start;
                        let to = (from + s.c as usize).min(quran.en.len());
                        let focus = focus_verse.get();
                        let mut copy_text = format!("{}\n", if b { &s.bn } else { &s.en });
                        let verses = (from..to).map(|vi| {
                            let (_, ayah, _) = quran.locate(vi);
                            let num = localize_digits(&ayah.to_string(), b);
                            let text = quran.verse(vi, b).to_string();
                            copy_text.push_str(&format!("({}) {}\n", num, text));
                            let is_focus = focus == Some(vi);
                            view! {
                                <div class="verse-row" class:focus=is_focus id=format!("verse-{}", vi)>
                                    <span class="verse-num">{num}</span>
                                    <p>{text}</p>
                                </div>
                            }
                        }).collect::<Vec<_>>();
                        let copy_all = copy_text.clone();
                        let copy_c = copy_notify.clone();
                        let at_first = idx == 0;
                        let at_last = idx + 1 >= quran.surahs.len();
                        let surah_title = if b { s.bn.clone() } else { s.en.clone() };
                        let meaning_part = if s.meaning == s.en { String::new() } else { format!(" · {}", s.meaning) };
                        let surah_sub = if b { format!("{}{} · {} আয়াত", s.en, meaning_part, localize_digits(&s.c.to_string(), true)) } else { format!("{}{} · {} verses", s.en, meaning_part, s.c) };
                        view! {
                            <section class="card surah-reader">
                                <div class="card-head slim">
                                    <div>
                                        <button class="link-btn" on:click=move |_| { focus_verse.set(None); mode.set(QMode::Surahs); }>{tr(b, "← All surahs", "← সব সূরা")}</button>
                                        <h2>{surah_title}</h2>
                                        <p class="sub">{surah_sub}</p>
                                    </div>
                                    <div class="row-actions">
                                        <button class="btn ghost small" on:click=move |_| surah_idx.update(|i| *i = i.saturating_sub(1)) disabled=at_first>{tr(b, "Previous", "আগের")}</button>
                                        <button class="btn ghost small" on:click=move |_| { let n = quran.surahs.len(); surah_idx.update(|i| *i = (*i + 1).min(n.saturating_sub(1))); focus_verse.set(None); } disabled=at_last>{tr(b, "Next", "পরের")}</button>
                                        <button class="btn secondary small" on:click=move |_| { let text = copy_all.clone(); copy_c(text); }>{tr(b, "Copy surah", "সূরা কপি")}</button>
                                    </div>
                                </div>
                                <div class="surah-verses">{verses}</div>
                                <p class="muted small center">{tr(b, "End of Surah", "সূরার সমাপ্তি")}{" "}{if b { s.bn.clone() } else { s.en.clone() }}</p>
                            </section>
                        }.into_any()
                    }
                    QMode::Juz => {
                        let juz = active_juz.get().clamp(1, 30);
                        let buttons = (1..=30usize).map(|j| {
                            view! {
                                <button class="juz-btn" class:active=move || active_juz.get() == j on:click=move |_| active_juz.set(j)>
                                    <small>{tr(b, "JUZ'", "পারা")}</small><strong>{localize_digits(&j.to_string(), b)}</strong>
                                </button>
                            }
                        }).collect::<Vec<_>>();
                        let key = format!("juz-{}", juz);
                        let read = read_map.get().get(&key).cloned().unwrap_or_default();
                        let toggle = make_toggle(key.clone());
                        let body = render_portion(&quran, &passages, &sections, &[juz], b, &read, toggle, copy_notify.clone());
                        let (from, to) = passages.juz_range(juz);
                        let first_ref = portion_range_ref(&quran, passages.starts.get(from).copied().unwrap_or(0), passages.passage_verses(from).1, b);
                        let last_idx = to.saturating_sub(1);
                        let last_ref = portion_range_ref(&quran, passages.starts.get(last_idx).copied().unwrap_or(0), passages.passage_verses(last_idx).1, b);
                        view! {
                            <div class="page-stack">
                                <section class="card juz-card">
                                    <div class="juz-grid">{buttons}</div>
                                </section>
                                <section class="card portion-card">
                                    <div class="card-head slim">
                                        <div>
                                            <span class="eyebrow">{tr(b, "JUZ' READER", "পারা পাঠ")}</span>
                                            <h3>{format!("{}{}{} → {}", tr(b, "Juz' ", "পারা "), localize_digits(&juz.to_string(), b), format!(" · {}", first_ref), last_ref)}</h3>
                                            <small class="muted">{tr(b, "Progress for each Juz' is kept separately from today's portion.", "প্রতিটি পারার অগ্রগতি আজকের অংশ থেকে আলাদাভাবে রাখা হয়।")}</small>
                                        </div>
                                    </div>
                                    {body}
                                </section>
                            </div>
                        }.into_any()
                    }
                    QMode::Search => {
                        let q = query.get().trim().to_lowercase();
                        let input = view! {
                            <section class="card search-card">
                                <div class="card-head slim">
                                    <div><span class="eyebrow">{tr(b, "SEARCH TRANSLATION", "অনুবাদে খুঁজুন")}</span><h3>{tr(b, "Find a word or phrase", "শব্দ বা বাক্য খুঁজুন")}</h3></div>
                                </div>
                                <div class="field">
                                    <input type="search" autocomplete="off" placeholder=tr(b, "For example: mercy, patience, prayer…", "যেমন: দয়া, ধৈর্য, নামাজ…")
                                        prop:value=move || query.get() on:input=move |ev| query.set(input_value(&ev)) />
                                    <small class="hint">{tr(b, "Search uses the selected language's translation only. Enter at least three characters.", "অনুসন্ধান শুধু নির্বাচিত ভাষার অনুবাদে চলে। অন্তত তিনটি অক্ষর লিখুন।")}</small>
                                </div>
                            </section>
                        };
                        if q.chars().count() < 3 {
                            return view! { <div class="page-stack">{input}</div> }.into_any();
                        }
                        let mut total = 0usize;
                        let mut hits: Vec<(usize, String, String)> = Vec::new();
                        let limit = quran.count.min(quran.en.len());
                        for i in 0..limit {
                            let text = quran.verse(i, b);
                            if text.to_lowercase().contains(&q) {
                                total += 1;
                                if hits.len() < 60 {
                                    hits.push((i, quran.surah_label(i, b), text.to_string()));
                                }
                            }
                        }
                        let shown = hits.len();
                        let result_views = hits.into_iter().map(|(vi, label, text)| {
                            let (si, _, _) = quran.locate(vi);
                            view! {
                                <button class="search-hit" on:click=move |_| { surah_idx.set(si); focus_verse.set(Some(vi)); mode.set(QMode::Reader); }>
                                    <span class="hit-ref">{label}</span>
                                    <p>{text}</p>
                                </button>
                            }
                        }).collect::<Vec<_>>();
                        let summary = if total == 0 {
                            tr(b, "No verse matched that search.", "এই অনুসন্ধানে কোনো আয়াত মেলেনি।").to_string()
                        } else if b {
                            format!("{}টি আয়াতে মিল পাওয়া গেছে · {}টি দেখানো হচ্ছে", localize_digits(&total.to_string(), true), localize_digits(&shown.to_string(), true))
                        } else {
                            format!("{} verses matched · showing {}", total, shown)
                        };
                        view! {
                            <div class="page-stack">
                                {input}
                                <section class="card">
                                    <p class="muted small">{summary}</p>
                                    <div class="search-results">{result_views}</div>
                                </section>
                            </div>
                        }.into_any()
                    }
                }
            }}
            <section class="card credits-card">
                <p class="muted small">{move || tr(bn(),
                    "Translations: Saheeh International (English) and Muhiuddin Khan (Bangla), stored in the app for offline reading. Passage and juz' boundaries: Tanzil Quran Metadata (CC BY 3.0, tanzil.net). The app reads the stored translation only and never splits text at run time.",
                    "অনুবাদ: সাহিহ ইন্টারন্যাশনাল (ইংরেজি) ও মুহিউদ্দিন খান (বাংলা), অফলাইনে পড়ার জন্য অ্যাপে সংরক্ষিত। অংশ ও পারার সীমা: তাঞ্জিল কুরআন মেটাডেটা (CC BY 3.0, tanzil.net)। অ্যাপ শুধু সংরক্ষিত অনুবাদ পড়ে, চলার সময় কোনো লেখা ভাগ করে না।")}</p>
            </section>
        </div>
    }
}

// ---------------------------------------------------------------------------
// Live observatory page
// ---------------------------------------------------------------------------

#[component]
pub fn AstronomyPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let has_location = move || ctx.settings.get().lat.is_some() && ctx.settings.get().lon.is_some();

    // Next eclipse is calculated once per session from the DE442S kernel.
    Effect::new(move |_| {
        if !ctx.ready.get() || ctx.eclipse_for.get_untracked() != 0 {
            return;
        }
        let from = bridge::now_ms();
        ctx.eclipse_for.set(from.max(1));
        let found = state::with_ephemeris(|e| prayer_core::ephemeris::next_eclipse(e, from, 900)).flatten();
        ctx.eclipse.set(found);
    });

    // Rise and set times are refreshed once per minute, not every second.
    let minute = Memo::new(move |_| ctx.now.get() / 60_000);
    let rise_set = RwSignal::new(None::<((Option<i64>, Option<i64>), (Option<i64>, Option<i64>), i32)>);
    Effect::new(move |_| {
        let _ = minute.get();
        let ready = ctx.ready.get();
        let s = ctx.settings.get();
        let (Some(lat), Some(lon)) = (s.lat, s.lon) else {
            rise_set.set(None);
            return;
        };
        if !ready {
            rise_set.set(None);
            return;
        }
        let now = ctx.now.get_untracked();
        let tz = bridge::tz_offset_for(ctx.today.get_untracked());
        let value = state::with_ephemeris(|e| {
            let sun = e.next_rise_set(prayer_core::ephemeris::NAIF_SUN, now, lat, lon);
            let moon = e.next_rise_set(NAIF_MOON, now, lat, lon);
            (sun, moon, tz)
        });
        rise_set.set(value);
    });

    view! {
        <div class="page-stack">
            <Show when=move || has_location() fallback=move || view! {
                <section class="card empty-card">
                    <span class="eyebrow">{move || tr(bn(), "LOCATION NEEDED", "অবস্থান প্রয়োজন")}</span>
                    <h2>{move || tr(bn(), "Set a location for the live sky", "সরাসরি আকাশ দেখতে অবস্থান সেট করুন")}</h2>
                    <p class="muted">{move || tr(bn(), "The astrolabe shows the sky above your saved latitude and longitude. The DE442S kernel itself is already loaded from the app files.", "অ্যাস্ট্রোল্যাব আপনার সংরক্ষিত অক্ষাংশ ও দ্রাঘিমাংশের উপরের আকাশ দেখায়। DE442S কার্নেল অ্যাপের ফাইল থেকেই লোড হয়।")}</p>
                    <button class="btn primary" on:click=move |_| ctx.page.set(Page::Settings)>{move || tr(bn(), "Open Settings", "সেটিংস খুলুন")}</button>
                </section>
            }>
                <AstrolabeCard large=true/>

                <div class="two-col">
                    <section class="card bodies-card">
                        <div class="card-head slim">
                            <div>
                                <span class="eyebrow">{move || tr(bn(), "DE442S POSITIONS", "DE442S অবস্থান")}</span>
                                <h3>{move || tr(bn(), "Sun, Moon and planets", "সূর্য, চাঁদ ও গ্রহ")}</h3>
                            </div>
                            <span class="live-pill"><span class="dot"></span>{move || tr(bn(), "1 second updates", "প্রতি সেকেন্ডে হালনাগাদ")}</span>
                        </div>
                        {move || {
                            let b = bn();
                            let tz = ctx.tz.get();
                            match ctx.snapshot.get() {
                                Some(snap) => {
                                    let mut rows: Vec<(String, String, String, String, String, String, String, String, String, String)> = Vec::new();
                                    let fmt_alt = |v: f64| localize_digits(&format!("{:+.1}°", v), b);
                                    let fmt_az = |v: f64| localize_digits(&format!("{:.1}°", v), b);
                                    let fmt_dec = |v: f64| localize_digits(&format!("{:+.2}°", v), b);
                                    let fmt_dist = |v: f64| localize_digits(&format!("{:.4}", v), b);
                                    let fmt_diam = |v: f64| localize_digits(&format!("{:.2}′", v * 60.0), b);
                                    rows.push(("sun".into(), "Sun".into(), "সূর্য".into(), fmt_alt(snap.sun.altitude), fmt_az(snap.sun.azimuth), fmt_dec(snap.sun.declination), fmt_dist(snap.sun.distance_au), "AU".into(), fmt_diam(snap.sun.angular_diameter_deg), if snap.sun.up { tr(b, "Above horizon", "দিগন্তের উপরে").into() } else { tr(b, "Below horizon", "দিগন্তের নিচে").into() }));
                                    rows.push(("moon".into(), "Moon".into(), "চাঁদ".into(), fmt_alt(snap.moon.altitude), fmt_az(snap.moon.azimuth), fmt_dec(snap.moon.declination), localize_digits(&format!("{:.0}", snap.moon.distance_km), b), "km".into(), fmt_diam(snap.moon.angular_diameter_deg), if snap.moon.up { tr(b, "Above horizon", "দিগন্তের উপরে").into() } else { tr(b, "Below horizon", "দিগন্তের নিচে").into() }));
                                    for p in &snap.planets {
                                        let name_en = match p.key.as_str() { "mercury" => "Mercury", "venus" => "Venus", "mars" => "Mars", "jupiter" => "Jupiter", "saturn" => "Saturn", _ => &p.name };
                                        let name_bn = match p.key.as_str() { "mercury" => "বুধ", "venus" => "শুক্র", "mars" => "মঙ্গল", "jupiter" => "বৃহস্পতি", "saturn" => "শনি", _ => &p.name };
                                        let illum = p.illumination.map(|v| localize_digits(&format!("{:.0}% lit", v * 100.0), b)).unwrap_or_default();
                                        let status = if p.up { format!("{} · {}", tr(b, "Above horizon", "দিগন্তের উপরে"), illum) } else { tr(b, "Below horizon", "দিগন্তের নিচে").to_string() };
                                        rows.push((p.key.clone(), name_en.to_string(), name_bn.to_string(), fmt_alt(p.altitude), fmt_az(p.azimuth), fmt_dec(p.declination), fmt_dist(p.distance_au), "AU".into(), fmt_diam(p.angular_diameter_deg), status));
                                    }
                                    let thead = view! {
                                        <thead><tr>
                                            <th>{tr(b, "Body", "বস্তু")}</th><th>{tr(b, "Altitude", "উচ্চতা")}</th><th>{tr(b, "Azimuth", "দিগন্তকোণ")}</th><th>{tr(b, "Declination", "অবনতি")}</th><th>{tr(b, "Distance", "দূরত্ব")}</th><th>{tr(b, "Diameter", "ব্যাস")}</th><th>{tr(b, "Visibility", "দৃশ্যমানতা")}</th>
                                        </tr></thead>
                                    };
                                    let body_rows = rows.into_iter().map(|(key, en, bn_name, alt, az, dec, dist, unit, diam, status)| {
                                        view! {
                                            <tr>
                                                <td><span class="body-dot" data-body=key></span><strong>{if b { bn_name } else { en }}</strong></td>
                                                <td>{alt}</td><td>{az}</td><td>{dec}</td>
                                                <td>{dist}<small>" "{unit}</small></td>
                                                <td>{diam}</td><td>{status}</td>
                                            </tr>
                                        }
                                    }).collect::<Vec<_>>();
                                    let precision = snap.precision.clone();
                                    let precision_line = format!("{}{} · {}", tr(b, "Refreshed once per second from the DE442S kernel. Geometric topocentric positions with IERS 2000B precession-nutation, ERA and delta-T. Local sidereal time: ", "DE442S কার্নেল থেকে প্রতি সেকেন্ডে হালনাগাদ। IERS 2000B অয়নচলন-নটেশন, ERA ও ডেল্টা-T সহ জ্যামিতিক টপোসেন্ট্রিক অবস্থান। স্থানীয় নাক্ষত্রিক সময়: "), localize_digits(&format!("{:.2}°", snap.lst), b), precision);
                                    view! {
                                        <div class="table-wrap">
                                            <table class="bodies-table">{thead}<tbody>{body_rows}</tbody></table>
                                        </div>
                                        <p class="muted small">{precision_line}</p>
                                    }.into_any()
                                }
                                None => {
                                    let message = match ctx.ephem.get().status {
                                        "error" => tr(b, "The DE442S kernel could not be loaded. The table needs the kernel; check the message below the astrolabe.", "DE442S কার্নেল লোড হয়নি। টেবিলের জন্য কার্নেল দরকার; অ্যাস্ট্রোল্যাবের নিচের বার্তা দেখুন।").to_string(),
                                        _ => tr(b, "Waiting for the DE442S kernel and the first live snapshot…", "DE442S কার্নেল ও প্রথম সরাসরি হিসাবের অপেক্ষায়…").to_string(),
                                    };
                                    view! { <p class="muted">{message}</p> }.into_any()
                                },
                            }
                        }}
                    </section>

                    <div class="side-stack">
                        <section class="card rise-card">
                            <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "HORIZON EVENTS", "দিগন্ত ঘটনা")}</span><h3>{move || tr(bn(), "Next rise and set", "পরবর্তী উদয় ও অস্ত")}</h3></div></div>
                            {move || {
                                let b = bn();
                                let s = ctx.settings.get();
                                let clock12 = s.clock12;
                                match rise_set.get() {
                                    Some(((sr, ss), (mr, ms), tz)) => {
                                        let f = |v: Option<i64>| v.map(|t| format_hm(t, tz, b, clock12)).unwrap_or_else(|| "—".into());
                                        let sun_line = if sr.is_some() || ss.is_some() { format!("{} {} · {} {}", tr(b, "rise", "উদয়"), f(sr), tr(b, "set", "অস্ত"), f(ss)) } else { tr(b, "The Sun does not cross the horizon soon at this latitude.", "এই অক্ষাংশে সূর্য শিগগিরই দিগন্ত পার করবে না।").to_string() };
                                        let moon_line = format!("{} {} · {} {}", tr(b, "rise", "উদয়"), f(mr), tr(b, "set", "অস্ত"), f(ms));
                                        view! {
                                            <div class="rise-rows">
                                                <div class="rise-row"><span class="rise-ico sun"></span><div><strong>{tr(b, "Sun", "সূর্য")}</strong><small>{sun_line}</small></div></div>
                                                <div class="rise-row"><span class="rise-ico moon"></span><div><strong>{tr(b, "Moon", "চাঁদ")}</strong><small>{moon_line}</small></div></div>
                                            </div>
                                            <p class="muted small">{tr(b, "Horizon threshold −0.833° for the Sun and Moon, from DE442S positions. Times use the device time zone and update every minute.", "সূর্য ও চাঁদের জন্য দিগন্ত সীমা −০.৮৩৩°, DE442S অবস্থান থেকে। সময় যন্ত্রের সময় অঞ্চলে, প্রতি মিনিটে হালনাগাদ।")}</p>
                                        }.into_any()
                                    }
                                    None => view! { <p class="muted small">{tr(b, "Rise and set times appear when the kernel and location are ready.", "কার্নেল ও অবস্থান প্রস্তুত হলে উদয়-অস্তের সময় দেখা যাবে।")}</p> }.into_any(),
                                }
                            }}
                        </section>

                        <section class="card eclipse-card">
                            <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "ECLIPSE ESTIMATE", "গ্রহণের অনুমান")}</span><h3>{move || tr(bn(), "Next eclipse from DE442S", "DE442S থেকে পরবর্তী গ্রহণ")}</h3></div></div>
                            {move || {
                                let b = bn();
                                if !ctx.ready.get() {
                                    return view! { <p class="muted small">{tr(b, "Waiting for the kernel…", "কার্নেলের অপেক্ষায়…")}</p> }.into_any();
                                }
                                if ctx.eclipse_for.get() == 0 {
                                    return view! { <p class="muted small">{tr(b, "Scanning the next 900 days…", "পরবর্তী ৯০০ দিন খোঁজা হচ্ছে…")}</p> }.into_any();
                                }
                                match ctx.eclipse.get() {
                                    Some(e) => {
                                        let tz = bridge::tz_offset_for(ctx.today.get_untracked());
                                        let date_text = format_gregorian(prayer_core::civil::local_datetime(e.utc_ms, tz).date, b);
                                        let time_text = format_hm(e.utc_ms, tz, b, ctx.settings.get().clock12);
                                        let kind = if e.kind == "solar" { tr(b, "Solar eclipse", "সূর্যগ্রহণ") } else { tr(b, "Lunar eclipse", "চন্দ্রগ্রহণ") };
                                        view! {
                                            <div class="eclipse-main">
                                                <span class="eclipse-kind">{kind}</span>
                                                <strong>{format!("{} · {}", date_text, time_text)}</strong>
                                                <small>{format!("{}{} · {}", tr(b, "Minimum separation ", "সর্বনিম্ন দূরত্ব "), localize_digits(&format!("{:.2}°", e.separation_deg), b), e.precision)}</small>
                                            </div>
                                            <p class="muted small">{tr(b, "This is a geocentric estimate of the next solar or lunar eclipse date and time. It is not a local visibility map. Local times use your device time zone.", "এটি পরবর্তী সূর্য বা চন্দ্রগ্রহণের তারিখ ও সময়ের ভূকেন্দ্রিক অনুমান। এটি স্থানীয় দৃশ্যমানতার মানচিত্র নয়। স্থানীয় সময় যন্ত্রের সময় অঞ্চলে।")}</p>
                                        }.into_any()
                                    }
                                    None => view! { <p class="muted small">{tr(b, "No solar or lunar eclipse was found in the next 900 days.", "পরবর্তী ৯০০ দিনে সূর্য বা চন্দ্রগ্রহণ পাওয়া যায়নি।")}</p> }.into_any(),
                                }
                            }}
                        </section>

                        <section class="card kernel-card">
                            <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "EPHEMERIS KERNEL", "এফেমেরিস কার্নেল")}</span><h3>"JPL DE442S"</h3></div></div>
                            <dl class="kernel-list">
                                <div><dt>{move || tr(bn(), "Status", "অবস্থা")}</dt><dd>{move || ctx.ephem.get().message}</dd></div>
                                <div><dt>{move || tr(bn(), "Segments", "সেগমেন্ট")}</dt><dd>{move || localize_digits(&ctx.ephem.get().segments.to_string(), bn())}</dd></div>
                                <div><dt>{move || tr(bn(), "Time span", "সময়সীমা")}</dt><dd>"1849-12-27 → 2150-01-21"</dd></div>
                                <div><dt>{move || tr(bn(), "Coverage", "আচ্ছাদন")}</dt><dd>"Sun · Moon · Mercury · Venus · Mars · Jupiter · Saturn · Earth–Moon barycentre"</dd></div>
                                <div><dt>{move || tr(bn(), "Kernel size", "কার্নেলের আকার")}</dt><dd>"32,701,440 bytes · 2 parts"</dd></div>
                                <div><dt>"SHA-256"</dt><dd class="mono">"54d97562…59323c"</dd></div>
                                <div><dt>{move || tr(bn(), "Frames", "ফ্রেম")}</dt><dd>"ICRF → IERS 2000B precession-nutation → ERA → topocentric horizon"</dd></div>
                            </dl>
                            <p class="muted small">{move || tr(bn(), "The kernel is bundled with the app and checked against its expected size and SHA-256 before use. It updates the astrolabe every second while the app is open.", "কার্নেল অ্যাপের সাথে বান্ডল করা এবং ব্যবহারের আগে প্রত্যাশিত আকার ও SHA-256 দিয়ে যাচাই করা হয়। অ্যাপ খোলা থাকলে এটি প্রতি সেকেন্ডে অ্যাস্ট্রোল্যাব হালনাগাদ করে।")}</p>
                        </section>
                    </div>
                </div>
            </Show>
        </div>
    }
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[component]
pub fn SettingsPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let backup_status = RwSignal::new(String::new());

    let export_backup = move |_| {
        let data = Persisted { version: prayer_core::VERSION.to_string(), settings: ctx.settings.get_untracked(), history: ctx.history.get_untracked() };
        let text = serde_json::to_string_pretty(&data).unwrap_or_default();
        let file = format!("prayer-times-backup-{}.json", ctx.today.get_untracked().iso());
        bridge::bridge_download(&file, &text);
        backup_status.set(tr(bn(), "Backup exported. Keep the JSON file somewhere safe.", "ব্যাকআপ রপ্তানি হয়েছে। JSON ফাইলটি নিরাপদ জায়গায় রাখুন।").to_string());
    };

    let import_backup = move |ev: web_sys::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let promise = bridge::bridge_read_text_file(&input);
        input.set_value("");
        wasm_bindgen_futures::spawn_local(async move {
            let text = JsFuture::from(promise).await.ok().and_then(|v| v.as_string()).unwrap_or_default();
            if text.trim().is_empty() {
                backup_status.set(tr(bn(), "No backup file was read.", "কোনো ব্যাকআপ ফাইল পড়া হয়নি।").to_string());
                return;
            }
            let b = bn();
            match serde_json::from_str::<Persisted>(&text) {
                Ok(mut data) => {
                    data.settings = data.settings.sanitize();
                    let mut current = ctx.history.get_untracked();
                    let mut added = 0usize;
                    for (key, ids) in data.history {
                        if CivilDate::parse_iso(&key).is_none() {
                            continue;
                        }
                        let entry = current.entry(key).or_default();
                        for id in ids {
                            if !entry.contains(&id) {
                                entry.push(id);
                                added += 1;
                            }
                        }
                        entry.sort();
                    }
                    ctx.settings.set(data.settings);
                    ctx.history.set(current);
                    ctx.persist();
                    bridge::bridge_set_autostart(ctx.settings.get_untracked().startup);
                    backup_status.set(if b {
                        format!("ব্যাকআপ থেকে সেটিংস প্রয়োগ হয়েছে ও {}টি নতুন সম্পন্ন অংশ যোগ হয়েছে।", localize_digits(&added.to_string(), true))
                    } else {
                        format!("Settings restored from the backup and {} new completed parts merged.", added)
                    });
                }
                Err(_) => backup_status.set(tr(b, "That file is not a valid Prayer Times JSON backup.", "ফাইলটি সঠিক Prayer Times JSON ব্যাকআপ নয়।").to_string()),
            }
        });
    };

    let reset_all = move |_| {
        let ok = web_sys::window()
            .and_then(|w| w.confirm_with_message("Reset all settings, prayer history and reading progress on this device? This cannot be undone.").ok())
            .unwrap_or(false);
        if !ok {
            return;
        }
        if let Some(storage) = web_sys::window().and_then(|w| w.local_storage().ok()).flatten() {
            let _ = storage.remove_item(NOTIFY_KEY);
            let _ = storage.remove_item(QURAN_READ_KEY);
        }
        ctx.settings.set(Settings::default());
        ctx.history.set(HashMap::new());
        ctx.persist();
        bridge::bridge_set_autostart(false);
        ctx.selected.set(ctx.today.get_untracked());
        ctx.toast.set(Some(tr(bn(), "All local data was reset.", "সব স্থানীয় তথ্য রিসেট হয়েছে।").to_string()));
        ctx.page.set(Page::Dashboard);
    };

    view! {
        <div class="page-stack settings-page">
            <section class="card">
                <LocationSetup/>
            </section>

            <section class="card settings-card">
                <div class="card-head slim">
                    <div><span class="eyebrow">{move || tr(bn(), "CALCULATION", "হিসাব")}</span><h3>{move || tr(bn(), "Prayer time method", "নামাজের সময়ের পদ্ধতি")}</h3></div>
                    <span class="muted small">{move || tr(bn(), "Applied to every page at once", "সব পাতায় একসাথে প্রয়োগ হয়")}</span>
                </div>
                <div class="settings-grid">
                    <div class="field">
                        <label for="set-method">{move || tr(bn(), "Calculation method", "হিসাব পদ্ধতি")}</label>
                        <select id="set-method" prop:value=move || ctx.settings.get().method on:change=move |ev| {
                            let v = input_value(&ev);
                            update_settings(ctx, |s| {
                                s.method = v;
                                let shia = prayer_core::prayer::method(&s.method).shia;
                                if shia { s.school = "jafari".into(); }
                                else if s.school == "jafari" { s.school = "hanafi".into(); }
                            });
                        }>
                            {METHODS.iter().map(|m| view! { <option value=m.key>{move || if bn() { m.bn } else { m.en }}</option> }).collect::<Vec<_>>()}
                        </select>
                        <small class="hint">{move || tr(bn(), "Default is Karachi (18° / 18°), the same as the original app.", "ডিফল্ট করাচি (১৮° / ১৮°), মূল অ্যাপের মতোই।")}</small>
                    </div>
                    <div class="field">
                        <label for="set-school">{move || tr(bn(), "Asr school", "আসরের মাযহাব")}</label>
                        <select id="set-school" prop:value=move || ctx.settings.get().school on:change=move |ev| {
                            let v = input_value(&ev);
                            update_settings(ctx, |s| {
                                let m = prayer_core::prayer::preset_for_school(&v, &s.method);
                                s.method = m.to_string();
                                s.school = v;
                            });
                        }>
                            {SCHOOLS.iter().map(|sc| view! { <option value=sc.key>{move || if bn() { sc.bn } else { sc.en }}</option> }).collect::<Vec<_>>()}
                        </select>
                    </div>
                    <div class="field">
                        <label for="set-highlat">{move || tr(bn(), "High-latitude rule", "উচ্চ-অক্ষাংশ নিয়ম")}</label>
                        <select id="set-highlat" prop:value=move || ctx.settings.get().high_latitude on:change=move |ev| { let v = input_value(&ev); update_settings(ctx, |s| s.high_latitude = v); }>
                            {HIGH_LATITUDE_RULES.iter().map(|(k, en, bn_text)| view! { <option value=*k>{move || if bn() { *bn_text } else { *en }}</option> }).collect::<Vec<_>>()}
                        </select>
                        <small class="hint">{move || tr(bn(), "Used where Fajr or Isha twilight does not end normally.", "যেখানে ফজর বা এশার আলোর সময় স্বাভাবিকভাবে শেষ হয় না।")}</small>
                    </div>
                    <div class="field">
                        <label for="set-hijri">{move || tr(bn(), "Hijri date adjustment", "হিজরি তারিখ সমন্বয়")}</label>
                        <select id="set-hijri" prop:value=move || ctx.settings.get().hijri_adjust.to_string() on:change=move |ev| {
                            if let Ok(v) = input_value(&ev).parse::<i32>() { update_settings(ctx, |s| s.hijri_adjust = v); }
                        }>
                            {(-3..=3).map(|n| {
                                let label = if n == 0 { tr(bn(), "0 days (default)", "০ দিন (ডিফল্ট)").to_string() } else if n > 0 { format!("{} {}", tr(bn(), "+ days", "+ দিন"), localize_digits(&n.to_string(), bn())) } else { format!("{} {}", tr(bn(), "− days", "− দিন"), localize_digits(&(-n).to_string(), bn())) };
                                view! { <option value=format!("{}", n)>{label}</option> }
                            }).collect::<Vec<_>>()}
                        </select>
                        <small class="hint">{move || tr(bn(), "Shift the predicted Hijri date if your local moon sighting differs.", "স্থানীয় চাঁদ দেখায় পার্থক্য থাকলে পূর্বাভাসিত হিজরি তারিখ সরান।")}</small>
                    </div>
                </div>
                <div class="adjust-block">
                    <span class="eyebrow">{move || tr(bn(), "MINUTE ADJUSTMENTS", "মিনিট সমন্বয়")}</span>
                    <div class="adjust-grid">
                        {[("fajr", "Fajr", "ফজর"), ("sunrise", "Sunrise", "সূর্যোদয়"), ("dhuhr", "Dhuhr", "যোহর"), ("asr", "Asr", "আসর"), ("maghrib", "Maghrib", "মাগরিব"), ("isha", "Isha", "ইশা")].into_iter().enumerate().map(|(i, (_, en, bn_text))| view! {
                            <div class="field compact-field">
                                <label for=format!("adj-{}", i)>{move || if bn() { bn_text } else { en }}</label>
                                <input id=format!("adj-{}", i) type="number" step="1" min="-60" max="60" prop:value=move || format!("{}", ctx.settings.get().adjustments[i]) on:input=move |ev| {
                                    if let Ok(v) = input_value(&ev).trim().parse::<f64>() { update_settings(ctx, |s| s.adjustments[i] = v); }
                                } />
                            </div>
                        }).collect::<Vec<_>>()}
                    </div>
                    <small class="hint">{move || tr(bn(), "Positive values add minutes, negative values subtract minutes. Adjustments are applied after the method and its built-in offsets.", "ধনাত্মক মান মিনিট যোগ করে, ঋণাত্মক মান বিয়োগ করে। পদ্ধতি ও তার নিজস্ব সমন্বয়ের পরে প্রয়োগ হয়।")}</small>
                </div>
            </section>

            <section class="card settings-card">
                <div class="card-head slim">
                    <div><span class="eyebrow">{move || tr(bn(), "APPEARANCE & LANGUAGE", "রূপ ও ভাষা")}</span><h3>{move || tr(bn(), "Theme, font and display", "থিম, ফন্ট ও প্রদর্শন")}</h3></div>
                    <span class="pill">{move || if bn() { theme_by_name(&ctx.settings.get().theme).bn } else { theme_by_name(&ctx.settings.get().theme).name }}</span>
                </div>
                <div class="theme-picker" role="group" aria-label="Themes">
                    {THEMES.iter().map(|t| {
                        let name = t.name;
                        view! {
                            <button class="theme-swatch" class:active=move || ctx.settings.get().theme == name title=move || if bn() { t.bn } else { t.name }
                                style=format!("--sw-bg:{};--sw-surface:{};--sw-accent:{}", t.bg, t.surface, t.accent)
                                on:click=move |_| update_settings(ctx, |s| s.theme = name.to_string())>
                                <span class="swatch-preview"><i class="sw-a"></i><i class="sw-b"></i><i class="sw-c"></i></span>
                                <span class="swatch-name">{move || if bn() { t.bn } else { t.name }}</span>
                            </button>
                        }
                    }).collect::<Vec<_>>()}
                </div>
                <div class="settings-grid">
                    <div class="field">
                        <label for="set-lang">{move || tr(bn(), "Language", "ভাষা")}</label>
                        <select id="set-lang" prop:value=move || ctx.settings.get().language on:change=move |ev| { let v = input_value(&ev); update_settings(ctx, |s| s.language = v); }>
                            <option value="en">"English"</option>
                            <option value="bn">"বাংলা"</option>
                        </select>
                    </div>
                    <div class="field">
                        <label for="set-font">{move || tr(bn(), "Font", "ফন্ট")}</label>
                        <select id="set-font" prop:value=move || ctx.settings.get().font on:change=move |ev| { let v = input_value(&ev); update_settings(ctx, |s| s.font = v); }>
                            {FONTS.iter().map(|f| view! { <option value=f.id>{move || if bn() { f.label_bn } else { f.label_en }}</option> }).collect::<Vec<_>>()}
                        </select>
                        <small class="hint">{move || tr(bn(), "All fonts are bundled and work offline. Bangla text uses Hind Siliguri as fallback.", "সব ফন্ট বান্ডল করা, অফলাইনে চলে। বাংলা লেখায় ফলব্যাক হিন্দ শিলিগুড়ি।")}</small>
                    </div>
                    <div class="field">
                        <label for="set-tick-style">{move || tr(bn(), "Tick sound style", "টিক শব্দের ধরন")}</label>
                        <select id="set-tick-style" prop:value=move || ctx.settings.get().tick_style on:change=move |ev| { let v = input_value(&ev); update_settings(ctx, |s| s.tick_style = v); }>
                            <option value="wooden">{move || tr(bn(), "Wooden · warm knock", "কাঠের · উষ্ণ ঠোকা")}</option>
                            <option value="soft">{move || tr(bn(), "Soft · gentle bell", "কোমল · মৃদু ঘণ্টা")}</option>
                            <option value="crystal">{move || tr(bn(), "Crystal · bright chime", "স্ফটিক · উজ্জ্বল ঝংকার")}</option>
                        </select>
                    </div>
                    <div class="field">
                        <label for="set-clock">{move || tr(bn(), "Clock format", "ঘড়ির ধরন")}</label>
                        <select id="set-clock" prop:value=move || if ctx.settings.get().clock12 { "12" } else { "24" } on:change=move |ev| { let v = input_value(&ev) == "12"; update_settings(ctx, |s| s.clock12 = v); }>
                            <option value="24">{move || tr(bn(), "24-hour (18:45)", "২৪-ঘণ্টা (১৮:৪৫)")}</option>
                            <option value="12">{move || tr(bn(), "12-hour (6:45 PM)", "১২-ঘণ্টা (৬:৪৫ PM)")}</option>
                        </select>
                    </div>
                    <div class="field">
                        <label for="set-temp">{move || tr(bn(), "Temperature unit", "তাপমাত্রার একক")}</label>
                        <select id="set-temp" prop:value=move || if ctx.settings.get().temp_f { "f" } else { "c" } on:change=move |ev| { let v = input_value(&ev) == "f"; update_settings(ctx, |s| s.temp_f = v); }>
                            <option value="c">"Celsius (°C, km/h)"</option>
                            <option value="f">"Fahrenheit (°F, mph)"</option>
                        </select>
                    </div>
                    <div class="toggles">
                        <label class="toggle"><input type="checkbox" prop:checked=move || ctx.settings.get().compact on:change=move |ev| { let v = is_checked(&ev); update_settings(ctx, |s| s.compact = v); } /><span>{move || tr(bn(), "Compact layout", "সংক্ষিপ্ত বিন্যাস")}</span></label>
                        <label class="toggle"><input type="checkbox" prop:checked=move || ctx.settings.get().sound on:change=move |ev| { let v = is_checked(&ev); update_settings(ctx, |s| s.sound = v); } /><span>{move || tr(bn(), "Peaceful tick sounds", "শান্ত টিক শব্দ")}</span></label>
                        <label class="toggle"><input type="checkbox" prop:checked=move || ctx.settings.get().tick_sound on:change=move |ev| { let v = is_checked(&ev); update_settings(ctx, |s| s.tick_sound = v); } /><span>{move || tr(bn(), "Play sound when marking", "টিক দিলে শব্দ বাজবে")}</span></label>
                    </div>
                </div>
            </section>

            <section class="card settings-card">
                <div class="card-head slim">
                    <div><span class="eyebrow">{move || tr(bn(), "REMINDERS & STARTUP", "রিমাইন্ডার ও স্টার্টআপ")}</span><h3>{move || tr(bn(), "Prayer notifications", "নামাজের নোটিফিকেশন")}</h3></div>
                </div>
                <div class="toggles wide">
                    <label class="toggle"><input type="checkbox" prop:checked=move || ctx.settings.get().notifications on:change=move |ev| {
                        let v = is_checked(&ev);
                        update_settings(ctx, |s| s.notifications = v);
                        if v {
                            bridge::bridge_notify("Prayer Times", tr(bn(), "Prayer reminders are on. A notification will appear before each prayer.", "নামাজের রিমাইন্ডার চালু হয়েছে। প্রতিটি নামাজের আগে নোটিফিকেশন আসবে।"), bridge::bridge_is_tauri());
                        }
                    } /><span>{move || tr(bn(), "Enable prayer reminders", "নামাজের রিমাইন্ডার চালু করুন")}</span></label>
                    <label class="toggle"><input type="checkbox" prop:checked=move || ctx.settings.get().startup on:change=move |ev| {
                        let v = is_checked(&ev);
                        update_settings(ctx, |s| s.startup = v);
                        bridge::bridge_set_autostart(v);
                    } /><span>{move || tr(bn(), "Start Prayer Times when I sign in (desktop app)", "সাইন-ইন করলে Prayer Times চালু হবে (ডেস্কটপ অ্যাপ)")}</span></label>
                </div>
                <div class="adjust-block">
                    <span class="eyebrow">{move || tr(bn(), "REMIND ME BEFORE (MINUTES)", "আগে মনে করিয়ে দিন (মিনিট)")}</span>
                    <div class="adjust-grid five">
                        {[("fajr", "Fajr", "ফজর"), ("dhuhr", "Dhuhr", "যোহর"), ("asr", "Asr", "আসর"), ("maghrib", "Maghrib", "মাগরিব"), ("isha", "Isha", "ইশা")].into_iter().enumerate().map(|(i, (_, en, bn_text))| view! {
                            <div class="field compact-field">
                                <label for=format!("rem-{}", i)>{move || if bn() { bn_text } else { en }}</label>
                                <input id=format!("rem-{}", i) type="number" min="0" max="120" step="1" prop:value=move || ctx.settings.get().reminders[i].to_string() on:input=move |ev| {
                                    if let Ok(v) = input_value(&ev).trim().parse::<i32>() { update_settings(ctx, |s| s.reminders[i] = v); }
                                } />
                            </div>
                        }).collect::<Vec<_>>()}
                    </div>
                    <div class="row-actions">
                        <button class="btn secondary small" on:click=move |_| {
                            bridge::bridge_notify("Prayer Times", tr(bn(), "Test notification from Prayer Times 2.0.0.", "Prayer Times ২.০.০ থেকে পরীক্ষামূলক নোটিফিকেশন।"), bridge::bridge_is_tauri());
                            backup_status.set(tr(bn(), "Test notification requested. Allow permission if the browser asks.", "পরীক্ষামূলক নোটিফিকেশন পাঠানো হয়েছে। ব্রাউজার অনুমতি চাইলে দিন।").to_string());
                        }>{move || tr(bn(), "Send test notification", "পরীক্ষামূলক নোটিফিকেশন পাঠান")}</button>
                    </div>
                    <small class="hint">{move || tr(bn(), "Reminders fire while the app or its desktop tray is open. Set 0 to notify exactly at the prayer time. Browser notifications also need permission from the browser.", "অ্যাপ বা ডেস্কটপ ট্রে খোলা থাকলে রিমাইন্ডার কাজ করে। ঠিক নামাজের সময় জানতে ০ দিন। ব্রাউজারে নোটিফিকেশনের জন্য অনুমতিও দরকার।")}</small>
                </div>
            </section>

            <section class="card settings-card">
                <div class="card-head slim">
                    <div><span class="eyebrow">{move || tr(bn(), "BACKUP & RESET", "ব্যাকআপ ও রিসেট")}</span><h3>{move || tr(bn(), "Your local data", "আপনার স্থানীয় তথ্য")}</h3></div>
                </div>
                <p class="muted small">{move || tr(bn(), "Settings, tracker progress and Qur'an reading progress stay in this browser's local storage. Export a JSON backup before clearing the browser or moving to another device. Import merges tracker progress and applies saved settings.", "সেটিংস, ট্র্যাকারের অগ্রগতি ও কুরআন পাঠের অগ্রগতি এই ব্রাউজারের লোকাল স্টোরেজে থাকে। ব্রাউজার পরিষ্কার বা অন্য ডিভাইসে যাওয়ার আগে JSON ব্যাকআপ রপ্তানি করুন। আমদানি করলে ট্র্যাকারের অগ্রগতি যুক্ত হয় ও সংরক্ষিত সেটিংস প্রয়োগ হয়।")}</p>
                <div class="row-actions">
                    <button class="btn primary" on:click=export_backup>{move || tr(bn(), "Export backup", "ব্যাকআপ রপ্তানি")}</button>
                    <label class="btn secondary file-btn">
                        <input type="file" accept=".json,application/json" on:change=import_backup />
                        <span inner_html=icon("daily")></span>{move || tr(bn(), "Import backup", "ব্যাকআপ আমদানি")}
                    </label>
                    <button class="btn ghost danger" on:click=reset_all>{move || tr(bn(), "Reset all local data", "সব স্থানীয় তথ্য রিসেট")}</button>
                </div>
                <p class="status-line" role="status">{move || backup_status.get()}</p>
            </section>

            <section class="card credits-card">
                <p class="muted small">{move || tr(bn(), "Tip: press ? for keyboard shortcuts, F11 for fullscreen and T to switch between dark and light themes. Device time zone is used for clock and prayer display; the saved coordinates decide the Sun's position and prayer times.", "পরামর্শ: কীবোর্ড শর্টকাটের জন্য ?, ফুলস্ক্রিনের জন্য F11 এবং গাঢ়/হালকা থিমের জন্য T চাপুন। ঘড়ি ও নামাজ দেখাতে যন্ত্রের সময় অঞ্চল ব্যবহৃত হয়; সূর্যের অবস্থান ও নামাজের সময় নির্ধারণ করে সংরক্ষিত স্থানাঙ্ক।")}</p>
            </section>
        </div>
    }
}

// ---------------------------------------------------------------------------
// About & sources
// ---------------------------------------------------------------------------

#[component]
pub fn AboutPage() -> impl IntoView {
    let ctx = expect_context::<Ctx>();
    let bn = move || ctx.bn();
    let features = [
        ("Dashboard", "ড্যাশবোর্ড", "Live clock, Hijri date, next prayer countdown, timetable, events, weather and daily reflection.", "সরাসরি ঘড়ি, হিজরি তারিখ, পরবর্তী নামাজের কাউন্টডাউন, সময়সূচি, ইভেন্ট, আবহাওয়া ও দৈনিক স্মরণ।"),
        ("Weekly tracker", "সাপ্তাহিক ট্র্যাকার", "Five Fard, Sunnah, Nafl and voluntary rings; Saturday–Friday grid; streak and history export.", "পাঁচ ফরজ, সুন্নাত, নফল ও স্বেচ্ছা রিং; শনিবার–শুক্রবার গ্রিড; ধারা ও ইতিহাস রপ্তানি।"),
        ("Daily", "দৈনিক", "Reflections with pager, Hijri day notes, Islamic history events and Qur'an revelation records.", "পেজারসহ স্মরণ, হিজরি দিনের নোট, ইসলামের ইতিহাস ও কুরআন অবতরণের বিবরণ।"),
        ("Qur'an", "কুরআন", "Offline English and Bangla translation, today's Juz' portion, all 114 surahs, 30 juz' and translation search.", "অফলাইন ইংরেজি ও বাংলা অনুবাদ, আজকের পারা, ১১৪টি সূরা, ৩০ পারা ও অনুবাদে অনুসন্ধান।"),
        ("Astronomy", "জ্যোতির্বিজ্ঞান", "Sleek real-time astrolabe from JPL DE442S, body readouts, rise/set times and next-eclipse estimate.", "JPL DE442S থেকে আধুনিক সরাসরি অ্যাস্ট্রোল্যাব, বস্তুর তথ্য, উদয়-অস্ত ও গ্রহণের অনুমান।"),
        ("Settings", "সেটিংস", "12 methods, 5 Asr schools, high-latitude rules, 20 themes, 21 fonts, English/Bangla, reminders and backups.", "১২ পদ্ধতি, ৫ আসর মাযহাব, উচ্চ-অক্ষাংশ নিয়ম, ২০ থিম, ২১ ফন্ট, ইংরেজি/বাংলা, রিমাইন্ডার ও ব্যাকআপ।"),
    ];
    let tech = [
        ("Rust", "Core prayer engine, DE442S SPK reader, crescent visibility, Hijri prediction and all interface logic.", "কোর নামাজ ইঞ্জিন, DE442S SPK রিডার, চাঁদ দেখার হিসাব, হিজরি পূর্বাভাস ও সব ইন্টারফেস যুক্তি।"),
        ("WebAssembly + Leptos", "The same core compiles to wasm32-unknown-unknown and drives the browser interface; this static web build is what GitHub Pages serves.", "একই কোর wasm32-unknown-unknown-এ কম্পাইল হয় ও ব্রাউজার ইন্টারফেস চালায়; GitHub Pages এই স্ট্যাটিক ওয়েব বিল্ড পরিবেশন করে।"),
        ("Tauri 2", "Optional Windows desktop shell with tray icon, native notifications and start-on-sign-in. Built by GitHub Actions.", "ঐচ্ছিক উইন্ডোজ ডেস্কটপ শেল — ট্রে আইকন, নেটিভ নোটিফিকেশন ও সাইন-ইনে চালু। GitHub Actions থেকে তৈরি হয়।"),
        ("JPL DE442S", "Planetary and lunar ephemeris, 1849–2150, split into two checksum-verified parts and read by a pure Rust SPK reader.", "গ্রহ ও চন্দ্রের এফেমেরিস, ১৮৪৯–২১৫০, যাচাইকৃত দুটি অংশে বিভক্ত এবং বিশুদ্ধ রাস্ট SPK রিডার দিয়ে পঠিত।"),
    ];
    view! {
        <div class="page-stack about-page">
            <section class="card about-hero">
                <div class="about-mark" inner_html=include_str!("../assets/icon.svg")></div>
                <div>
                    <span class="eyebrow">{move || tr(bn(), "ABOUT", "সম্পর্কে")}</span>
                    <h2>"Prayer Times 2.0.0"</h2>
                    <p class="sub">{move || tr(bn(), "Rust Edition — a complete rewrite of Prayer Times 5.7.1 with the prayer engine, ephemeris reader, Hijri prediction, tracker, Qur'an reader and astrolabe written in Rust.", "রাস্ট সংস্করণ — Prayer Times 5.7.1-এর সম্পূর্ণ পুনর্লিখন; নামাজ ইঞ্জিন, এফেমেরিস রিডার, হিজরি পূর্বাভাস, ট্র্যাকার, কুরআন পাঠ ও অ্যাস্ট্রোল্যাব সব রাস্টে লেখা।")}</p>
                    <div class="welcome-badges"><span class="badge">"v2.0.0"</span><span class="badge">"Rust"</span><span class="badge">"WebAssembly"</span><span class="badge">"Tauri 2"</span><span class="badge">"DE442S"</span><span class="badge">"Offline-first"</span></div>
                </div>
            </section>

            <section class="card">
                <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "WHAT IS INSIDE", "যা আছে")}</span><h3>{move || tr(bn(), "Features kept from 5.7.1 and rebuilt in Rust", "৫.৭.১-এর সব বৈশিষ্ট্য, রাস্টে পুনর্নির্মিত")}</h3></div></div>
                <div class="about-grid">
                    {features.into_iter().map(|(en, bn_t, en_d, bn_d)| view! {
                        <div class="about-item"><strong>{move || if bn() { bn_t } else { en }}</strong><p>{move || if bn() { bn_d } else { en_d }}</p></div>
                    }).collect::<Vec<_>>()}
                </div>
            </section>

            <div class="two-col">
                <section class="card">
                    <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "TECHNOLOGY", "প্রযুক্তি")}</span><h3>{move || tr(bn(), "How it is built", "কীভাবে তৈরি")}</h3></div></div>
                    <div class="tech-list">
                        {tech.into_iter().map(|(name, en_d, bn_d)| view! {
                            <div class="tech-item"><strong>{name}</strong><p>{move || if bn() { bn_d } else { en_d }}</p></div>
                        }).collect::<Vec<_>>()}
                    </div>
                </section>
                <section class="card">
                    <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "SOURCES & LICENCES", "উৎস ও লাইসেন্স")}</span><h3>{move || tr(bn(), "Credits", "কৃতজ্ঞতা")}</h3></div></div>
                    <ul class="credits-list">
                        <li><strong>"JPL DE442S"</strong><span>{move || tr(bn(), "NASA Jet Propulsion Laboratory planetary and lunar ephemeris. Caltech/JPL licence terms are in the LICENSES file.", "নাসা জেট প্রপালশন ল্যাবরেটরির গ্রহ ও চন্দ্রের এফেমেরিস। Caltech/JPL লাইসেন্সের শর্ত LICENSES ফাইলে আছে।")}</span></li>
                        <li><strong>"Moon sighting"</strong><span>{move || tr(bn(), "Odeh crescent-visibility criterion, based on Aric Camarata's moon-sighting work (MIT). Full notice: LICENSES-moon-sighting.txt.", "ওদেহ চাঁদ-দেখার মানদণ্ড, অ্যারিক কামারাতার moon-sighting কাজের ভিত্তিতে (MIT)। পূর্ণ বিজ্ঞপ্তি: LICENSES-moon-sighting.txt।")}</span></li>
                        <li><strong>{move || tr(bn(), "Qur'an translation", "কুরআনের অনুবাদ")}</strong><span>{move || tr(bn(), "Saheeh International (English) and Muhiuddin Khan (Bangla). Passage and juz' boundaries: Tanzil Quran Metadata (CC BY 3.0, tanzil.net).", "সাহিহ ইন্টারন্যাশনাল (ইংরেজি) ও মুহিউদ্দিন খান (বাংলা)। অংশ ও পারার সীমা: তাঞ্জিল কুরআন মেটাডেটা (CC BY 3.0, tanzil.net)।")}</span></li>
                        <li><strong>{move || tr(bn(), "Fonts", "ফন্ট")}</strong><span>{move || tr(bn(), "Inter, Manrope, Outfit, Plus Jakarta Sans, Fraunces, Lato, Nunito, Source Sans 3, IBM Plex Sans, Lora, Hind Siliguri, Noto Sans Bengali, Noto Serif Bengali, Anek Bangla, Tiro Bangla, Kalpurush, Bornomala and SolaimanLipi are under the SIL Open Font License; Siyam Rupali and AdorshoLipi are under GNU GPL. Aref Ruqaa (Alhamdulillah calligraphy) is OFL. See LICENSES.", "Inter, Manrope, Outfit, Plus Jakarta Sans, Fraunces, Lato, Nunito, Source Sans 3, IBM Plex Sans, Lora, হিন্দ শিলিগুড়ি, নোটো সান্স বাংলা, নোটো সেরিফ বাংলা, অনেক বাংলা, তিরো বাংলা, কালপুরুষ, বর্ণমালা ও সোলাইমানলিপি SIL Open Font License-এর আওতায়; সিয়াম রূপালি ও আদর্শলিপি GNU GPL-এর আওতায়। Aref Ruqaa (আলহামদুলিল্লাহ ক্যালিগ্রাফি) OFL। LICENSES দেখুন।")}</span></li>
                        <li><strong>"GeoNames"</strong><span>{move || tr(bn(), "Town and city names with coordinates for offline place search (GeoNames gazetteer, CC BY 4.0). Country names are included in the bundled list.", "অফলাইন স্থান অনুসন্ধানের জন্য শহরের নাম ও স্থানাঙ্ক (GeoNames গেজেটিয়ার, CC BY 4.0)। সংযুক্ত তালিকায় দেশের নামও আছে।")}</span></li>
                        <li><strong>"Open-Meteo"</strong><span>{move || tr(bn(), "Weather forecast and air quality are fetched from open-meteo.com only when the weather card loads; no key is needed and no personal data is sent.", "আবহাওয়ার পূর্বাভাস ও বায়ুর গুণমান শুধু আবহাওয়া কার্ড লোড হলে open-meteo.com থেকে আনা হয়; কোনো কী লাগে না, ব্যক্তিগত তথ্য পাঠানো হয় না।")}</span></li>
                        <li><strong>{move || tr(bn(), "Original app", "মূল অ্যাপ")}</strong><span>{move || tr(bn(), "Prayer Times 5.7.1 supplied the calculation rules, content, Qur'an data, fonts and visual references. This rewrite keeps those features and replaces the implementation with Rust.", "Prayer Times 5.7.1 থেকে হিসাবের নিয়ম, কনটেন্ট, কুরআনের তথ্য, ফন্ট ও দৃশ্যগত রেফারেন্স নেওয়া হয়েছে। এই পুনর্লিখনে সব বৈশিষ্ট্য রাখা হয়েছে এবং বাস্তবায়ন রাস্টে করা হয়েছে।")}</span></li>
                    </ul>
                </section>
            </div>

            <section class="card privacy-card">
                <div class="card-head slim"><div><span class="eyebrow">{move || tr(bn(), "PRIVACY", "গোপনীয়তা")}</span><h3>{move || tr(bn(), "Local-first by design", "স্বভাবতই লোকাল-ফার্স্ট")}</h3></div></div>
                <p class="muted">{move || tr(bn(), "No account, no sign-in and no analytics are used. Settings and progress stay in local storage on this device. Prayer calculations, the astrolabe, Hijri prediction, Qur'an reading and place search all work offline. Only the weather panel uses the network, and only to open-meteo.com.", "কোনো অ্যাকাউন্ট, সাইন-ইন বা অ্যানালিটিক্স নেই। সেটিংস ও অগ্রগতি এই ডিভাইসের লোকাল স্টোরেজে থাকে। নামাজের হিসাব, অ্যাস্ট্রোল্যাব, হিজরি পূর্বাভাস, কুরআন পাঠ ও স্থান অনুসন্ধান সব অফলাইনে চলে। শুধু আবহাওয়ার প্যানেল নেটওয়ার্ক ব্যবহার করে, তাও শুধু open-meteo.com-এ।")}</p>
            </section>
        </div>
    }
}
