//! Themes, bundled font list and bilingual labels.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub bn: &'static str,
    pub mode: &'static str,
    pub bg: &'static str,
    pub surface: &'static str,
    pub accent: &'static str,
}

pub const THEMES: &[Theme] = &[
    Theme { name: "Obsidian", bn: "অবসিডিয়ান", mode: "dark", bg: "#0d1418", surface: "#172228", accent: "#7fd4b8" },
    Theme { name: "Midnight", bn: "মধ্যরাত", mode: "dark", bg: "#0d1626", surface: "#17263d", accent: "#86b9ec" },
    Theme { name: "Forest", bn: "বন", mode: "dark", bg: "#0e1a15", surface: "#172a21", accent: "#8fd0a3" },
    Theme { name: "Burgundy", bn: "বার্গান্ডি", mode: "dark", bg: "#1d1218", surface: "#2d1d27", accent: "#e4a4b6" },
    Theme { name: "Graphite", bn: "গ্রাফাইট", mode: "dark", bg: "#15181b", surface: "#22272c", accent: "#cbd5dc" },
    Theme { name: "Desert Night", bn: "মরু রাত", mode: "dark", bg: "#17120e", surface: "#261d16", accent: "#e8b97c" },
    Theme { name: "Indigo Dusk", bn: "নীল সন্ধ্যা", mode: "dark", bg: "#101024", surface: "#1c1c3b", accent: "#a7b4ff" },
    Theme { name: "Emerald Night", bn: "পান্না রাত", mode: "dark", bg: "#0a1613", surface: "#132621", accent: "#6fe7ba" },
    Theme { name: "Charcoal Copper", bn: "কয়লা তামা", mode: "dark", bg: "#141210", surface: "#221e1b", accent: "#dfa570" },
    Theme { name: "Deep Plum", bn: "গভীর বরই", mode: "dark", bg: "#170e14", surface: "#271822", accent: "#efb2d2" },
    Theme { name: "Porcelain", bn: "পোর্সেলিন", mode: "light", bg: "#eff2ee", surface: "#ffffff", accent: "#2d7359" },
    Theme { name: "Ivory", bn: "আইভরি", mode: "light", bg: "#f4efe4", surface: "#fffaf1", accent: "#8a6a36" },
    Theme { name: "Mist Blue", bn: "কুয়াশা নীল", mode: "light", bg: "#eaf1f6", surface: "#ffffff", accent: "#326894" },
    Theme { name: "Sage", bn: "সেজ", mode: "light", bg: "#eaf1e8", surface: "#ffffff", accent: "#3d7650" },
    Theme { name: "Rose", bn: "গোলাপ", mode: "light", bg: "#f6eded", surface: "#fffafa", accent: "#a05264" },
    Theme { name: "Sandstone", bn: "বেলেপাথর", mode: "light", bg: "#f4eee4", surface: "#fffcf7", accent: "#8a5a2d" },
    Theme { name: "Pearl Mint", bn: "মুক্তা পুদিনা", mode: "light", bg: "#ebf5f0", surface: "#ffffff", accent: "#24705b" },
    Theme { name: "Linen", bn: "লিনেন", mode: "light", bg: "#f3efe6", surface: "#fffdf8", accent: "#6b5344" },
    Theme { name: "Dawn Peach", bn: "ভোরের পীচ", mode: "light", bg: "#f9eee8", surface: "#fff9f6", accent: "#b55432" },
    Theme { name: "Sky Lilac", bn: "আকাশ লিলাক", mode: "light", bg: "#efedf8", surface: "#fdfcff", accent: "#554694" },
];

pub fn theme_by_name(name: &str) -> &'static Theme {
    THEMES.iter().find(|t| t.name == name).unwrap_or(&THEMES[0])
}

fn hex_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim_start_matches('#');
    if h.len() < 6 {
        return (0.0, 0.0, 0.0);
    }
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0) as f64;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0) as f64;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0) as f64;
    (r, g, b)
}

fn rgb_hex(r: f64, g: f64, b: f64) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        r.round().clamp(0.0, 255.0) as u8,
        g.round().clamp(0.0, 255.0) as u8,
        b.round().clamp(0.0, 255.0) as u8
    )
}

pub fn mix_hex(a: &str, b: &str, t: f64) -> String {
    let (ar, ag, ab) = hex_rgb(a);
    let (br, bg, bb) = hex_rgb(b);
    rgb_hex(ar + (br - ar) * t, ag + (bg - ag) * t, ab + (bb - ab) * t)
}

pub fn rgba_hex(hex: &str, alpha: f64) -> String {
    let (r, g, b) = hex_rgb(hex);
    format!("rgba({}, {}, {}, {:.3})", r as u8, g as u8, b as u8, alpha)
}

/// CSS custom properties for a theme. All colours are derived from the five
/// palette values, so every theme has balanced contrast for text and the
/// astrolabe's fine lines.
pub fn theme_css(theme: &Theme, font_stack: &str) -> String {
    let dark = theme.mode == "dark";
    let text = if dark { "#f1f4f1" } else { "#1f2824" };
    let muted = if dark { "#9aa9a5" } else { "#65736c" };
    let line = if dark { rgba_hex("#ffffff", 0.10) } else { rgba_hex("#1f2824", 0.12) };
    let surface2 = if dark { mix_hex(theme.surface, "#ffffff", 0.045) } else { mix_hex(theme.surface, theme.bg, 0.35) };
    let accent_soft = rgba_hex(theme.accent, if dark { 0.16 } else { 0.12 });
    let accent_line = rgba_hex(theme.accent, if dark { 0.42 } else { 0.36 });
    let good = if dark { "#67c891" } else { "#247a4d" };
    let gold = if dark { "#e2bd78" } else { "#8f6b2e" };
    let fard = if dark { "#f3f6f4" } else { "#34423c" };
    let nafl = if dark { "#dfe7eb" } else { "#252b2e" };
    let ink_on_accent = if dark { "#08110f" } else { "#ffffff" };
    let shadow = if dark { "0 24px 60px rgba(0,0,0,.42)" } else { "0 18px 45px rgba(32,44,38,.12)" };
    let astro_plate = if dark { rgba_hex(&mix_hex(theme.bg, theme.accent, 0.08), 0.92) } else { rgba_hex("#ffffff", 0.78) };
    let astro_line = if dark { rgba_hex(theme.accent, 0.16) } else { rgba_hex(theme.accent, 0.18) };
    let astro_strong = if dark { rgba_hex(theme.accent, 0.82) } else { rgba_hex(theme.accent, 0.88) };
    let astro_horizon = if dark { rgba_hex(gold, 0.78) } else { rgba_hex(gold, 0.85) };
    let astro_star = if dark { "#edf4f6" } else { "#32424a" };
    format!(
        "--bg:{bg};--surface:{surface};--surface-2:{surface2};--text:{text};--muted:{muted};--line:{line};--accent:{accent};--accent-soft:{accent_soft};--accent-line:{accent_line};--accent-ink:{ink_on_accent};--good:{good};--gold:{gold};--fard:{fard};--nafl:{nafl};--sunnah:#2f9e6b;--vol:#d12a4c;--seasonal:#e8a33d;--shadow:{shadow};--astro-plate:{astro_plate};--astro-line:{astro_line};--astro-strong:{astro_strong};--astro-horizon:{astro_horizon};--astro-star:{astro_star};--font:{font}",
        bg = theme.bg,
        surface = theme.surface,
        surface2 = surface2,
        text = text,
        muted = muted,
        line = line,
        accent = theme.accent,
        accent_soft = accent_soft,
        accent_line = accent_line,
        ink_on_accent = ink_on_accent,
        good = good,
        gold = gold,
        fard = fard,
        nafl = nafl,
        shadow = shadow,
        astro_plate = astro_plate,
        astro_line = astro_line,
        astro_strong = astro_strong,
        astro_horizon = astro_horizon,
        astro_star = astro_star,
        font = font_stack,
    )
}

pub struct FontDef {
    pub id: &'static str,
    pub label_en: &'static str,
    pub label_bn: &'static str,
    pub stack: &'static str,
}

const EN_FALLBACK: &str = "\"Hind Siliguri\", \"Segoe UI Variable\", \"Segoe UI\", system-ui, sans-serif";
const BN_FALLBACK: &str = "\"Segoe UI Variable\", \"Segoe UI\", \"Nirmala UI\", system-ui, sans-serif";

pub const FONTS: &[FontDef] = &[
    FontDef { id: "system", label_en: "System default", label_bn: "সিস্টেম ডিফল্ট", stack: "\"Segoe UI Variable\", \"Segoe UI\", \"Nirmala UI\", \"Hind Siliguri\", system-ui, sans-serif" },
    FontDef { id: "inter", label_en: "Inter · clean sans", label_bn: "Inter · পরিচ্ছন্ন সানস", stack: "\"Inter\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "manrope", label_en: "Manrope · geometric", label_bn: "Manrope · জ্যামিতিক", stack: "\"Manrope\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "outfit", label_en: "Outfit · modern", label_bn: "Outfit · আধুনিক", stack: "\"Outfit\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "jakarta", label_en: "Plus Jakarta Sans · soft", label_bn: "Plus Jakarta Sans · কোমল", stack: "\"Plus Jakarta Sans\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "fraunces", label_en: "Fraunces · soft serif", label_bn: "Fraunces · কোমল সেরিফ", stack: "\"Fraunces\", \"Hind Siliguri\", \"Segoe UI\", serif" },
    FontDef { id: "lato", label_en: "Lato · warm sans", label_bn: "Lato · উষ্ণ সানস", stack: "\"Lato\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "nunito", label_en: "Nunito · rounded", label_bn: "Nunito · গোলাকার", stack: "\"Nunito\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "sourcesans", label_en: "Source Sans 3 · readable", label_bn: "Source Sans 3 · সহজপাঠ্য", stack: "\"Source Sans 3\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "plex", label_en: "IBM Plex Sans · technical", label_bn: "IBM Plex Sans · প্রযুক্তিগত", stack: "\"IBM Plex Sans\", \"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "lora", label_en: "Lora · book serif", label_bn: "Lora · বইয়ের সেরিফ", stack: "\"Lora\", \"Hind Siliguri\", \"Segoe UI\", serif" },
    FontDef { id: "hind", label_en: "Hind Siliguri · clean sans", label_bn: "Hind Siliguri · পরিচ্ছন্ন সানস", stack: "\"Hind Siliguri\", \"Segoe UI\", system-ui, sans-serif" },
    FontDef { id: "notosans", label_en: "Noto Sans Bengali · neutral", label_bn: "Noto Sans Bengali · নিরপেক্ষ", stack: "\"Noto Sans Bengali\", \"Hind Siliguri\", \"Segoe UI\", sans-serif" },
    FontDef { id: "notoserif", label_en: "Noto Serif Bengali · book serif", label_bn: "Noto Serif Bengali · সেরিফ", stack: "\"Noto Serif Bengali\", \"Hind Siliguri\", \"Segoe UI\", serif" },
    FontDef { id: "anek", label_en: "Anek Bangla · modern", label_bn: "Anek Bangla · আধুনিক", stack: "\"Anek Bangla\", \"Hind Siliguri\", \"Segoe UI\", sans-serif" },
    FontDef { id: "tiro", label_en: "Tiro Bangla · editorial serif", label_bn: "Tiro Bangla · সম্পাদকীয় সেরিফ", stack: "\"Tiro Bangla\", \"Hind Siliguri\", \"Segoe UI\", serif" },
    FontDef { id: "kalpurush", label_en: "Kalpurush · clear text", label_bn: "কালপুরুষ · স্পষ্ট লেখা", stack: "\"Kalpurush\", \"Hind Siliguri\", \"Segoe UI\", sans-serif" },
    FontDef { id: "siyam", label_en: "Siyam Rupali · newspaper", label_bn: "সিয়াম রূপালী · সংবাদপত্র", stack: "\"Siyam Rupali\", \"Hind Siliguri\", \"Segoe UI\", sans-serif" },
    FontDef { id: "solaiman", label_en: "SolaimanLipi · familiar", label_bn: "সোলাইমানলিপি · পরিচিত", stack: "\"SolaimanLipi\", \"Hind Siliguri\", \"Segoe UI\", sans-serif" },
    FontDef { id: "bornomala", label_en: "Bornomala · book text", label_bn: "বর্ণমালা · বইয়ের লেখা", stack: "\"Bornomala\", \"Hind Siliguri\", \"Segoe UI\", serif" },
    FontDef { id: "adorsho", label_en: "AdorshoLipi · classic", label_bn: "আদর্শলিপি · ক্লাসিক", stack: "\"AdorshoLipi\", \"Hind Siliguri\", \"Segoe UI\", serif" },
];

pub fn font_by_id(id: &str) -> &'static FontDef {
    FONTS.iter().find(|f| f.id == id).unwrap_or(&FONTS[0])
}

pub fn font_stack(id: &str) -> &'static str {
    font_by_id(id).stack
}

pub fn tr<'a>(bn: bool, en: &'a str, bn_text: &'a str) -> &'a str {
    if bn { bn_text } else { en }
}

pub fn prayer_name(key: &str, bn: bool) -> &'static str {
    match (key, bn) {
        ("fajr", false) => "Fajr", ("fajr", true) => "ফজর",
        ("sunrise", false) => "Sunrise", ("sunrise", true) => "সূর্যোদয়",
        ("dhuhr", false) => "Dhuhr", ("dhuhr", true) => "যোহর",
        ("jumuah", false) => "Dhuhr / Jumu'ah", ("jumuah", true) => "যোহর / জুমা",
        ("asr", false) => "Asr", ("asr", true) => "আসর",
        ("maghrib", false) => "Maghrib", ("maghrib", true) => "মাগরিব",
        ("isha", false) => "Isha", ("isha", true) => "ইশা",
        ("sunset", false) => "Sunset", ("sunset", true) => "সূর্যাস্ত",
        ("duha", false) => "Duha", ("duha", true) => "দুহা",
        ("awwabin", false) => "Awwabin", ("awwabin", true) => "আওয়াবিন",
        ("tahajjud", false) => "Tahajjud", ("tahajjud", true) => "তাহাজ্জুদ",
        ("witr", false) => "Witr", ("witr", true) => "বিতর",
        ("tarawih", false) => "Tarawih", ("tarawih", true) => "তারাবিহ",
        ("eid_prayer", false) => "Eid prayer", ("eid_prayer", true) => "ঈদের নামাজ",
        ("qiyam", false) => "Qiyam", ("qiyam", true) => "কিয়াম",
        ("jafari_midnight", false) => "Midnight", ("jafari_midnight", true) => "মধ্যরাত",
        _ => "",
    }
}

pub fn weather_text(code: u32, bn: bool) -> &'static str {
    let en = match code {
        0 => "Clear sky", 1 | 2 => "Partly cloudy", 3 => "Overcast", 45 | 48 => "Fog",
        51 | 53 | 55 | 56 | 57 => "Drizzle", 61 | 63 | 65 | 66 | 67 => "Rain",
        71 | 73 | 75 | 77 => "Snow", 80 | 81 | 82 => "Rain showers", 85 | 86 => "Snow showers",
        95 | 96 | 99 => "Thunderstorm", _ => "Weather",
    };
    let bn_text = match code {
        0 => "পরিষ্কার আকাশ", 1 | 2 => "আংশিক মেঘলা", 3 => "মেঘাচ্ছন্ন", 45 | 48 => "কুয়াশা",
        51 | 53 | 55 | 56 | 57 => "গুঁড়ি গুঁড়ি বৃষ্টি", 61 | 63 | 65 | 66 | 67 => "বৃষ্টি",
        71 | 73 | 75 | 77 => "তুষারপাত", 80 | 81 | 82 => "বৃষ্টির ঝাপটা", 85 | 86 => "তুষার ঝাপটা",
        95 | 96 | 99 => "বজ্রসহ বৃষ্টি", _ => "আবহাওয়া",
    };
    if bn { bn_text } else { en }
}

pub fn compass(az: f64, bn: bool) -> &'static str {
    let dirs_en = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let dirs_bn = ["উ", "উপূ", "পূ", "দপূ", "দ", "দপ", "প", "উপ"];
    let idx = ((az / 45.0).round() as i32).rem_euclid(8) as usize;
    if bn { dirs_bn[idx] } else { dirs_en[idx] }
}
