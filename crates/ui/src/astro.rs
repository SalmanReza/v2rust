//! Sleek observatory astrolabe and progress-ring SVG generators.
//! Everything is drawn from the live DE442S positions and the shared
//! stereographic projection; no bitmap images or external libraries are used.

use std::fmt::Write;

use prayer_core::astronomy::{
    local_sidereal_degrees, norm360, plate_point, plate_point_from_horizon, projection_hemisphere, OBLIQUITY_DEG,
    RAD,
};
use prayer_core::ephemeris::SkySnapshot;

use crate::schedule::{Layer, RingLayer};

const CX: f64 = 320.0;
const CY: f64 = 326.0;
const PLATE_R: f64 = 244.0;
const RING_INNER: f64 = 256.0;
const RING_OUTER: f64 = 272.0;
const RIM: f64 = 298.0;

struct Star {
    name: &'static str,
    bn: &'static str,
    ra: f64,
    dec: f64,
    label: bool,
}

const STARS: &[Star] = &[
    Star { name: "Sirius", bn: "লুব্ধক", ra: 101.287, dec: -16.716, label: true },
    Star { name: "Canopus", bn: "ক্যানোপাস", ra: 95.988, dec: -52.696, label: false },
    Star { name: "Arcturus", bn: "স্বাতী", ra: 213.915, dec: 19.182, label: true },
    Star { name: "Vega", bn: "অভিজিৎ", ra: 279.234, dec: 38.784, label: true },
    Star { name: "Capella", bn: "ব্রহ্মহৃদয়", ra: 79.172, dec: 45.998, label: false },
    Star { name: "Rigel", bn: "রিগেল", ra: 78.634, dec: -8.202, label: false },
    Star { name: "Procyon", bn: "প্রোসিয়ন", ra: 114.825, dec: 5.225, label: false },
    Star { name: "Betelgeuse", bn: "আর্দ্রা", ra: 88.793, dec: 7.407, label: true },
    Star { name: "Altair", bn: "শ্রবণা", ra: 297.696, dec: 8.868, label: true },
    Star { name: "Aldebaran", bn: "রোহিণী", ra: 68.980, dec: 16.509, label: false },
    Star { name: "Spica", bn: "চিত্রা", ra: 201.298, dec: -11.161, label: false },
    Star { name: "Antares", bn: "জ্যেষ্ঠা", ra: 247.351, dec: -26.432, label: false },
    Star { name: "Pollux", bn: "পোলাক্স", ra: 116.329, dec: 28.026, label: false },
    Star { name: "Regulus", bn: "মঘা", ra: 152.093, dec: 11.967, label: false },
];

fn pstr(points: &[(f64, f64)], close: bool) -> String {
    let mut out = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        if i == 0 {
            let _ = write!(out, "M{:.1} {:.1}", x, y);
        } else {
            let _ = write!(out, "L{:.1} {:.1}", x, y);
        }
    }
    if close {
        out.push('Z');
    }
    out
}

fn planet_color(key: &str) -> &'static str {
    match key {
        "mercury" => "#b8c4cf",
        "venus" => "#f4d58e",
        "mars" => "#e57a5a",
        "jupiter" => "#e8c08a",
        "saturn" => "#dfd0a4",
        _ => "#ffffff",
    }
}

/// The complete live astrolabe. `bn` switches the few printed labels to Bangla.
pub fn astrolabe_svg(snapshot: Option<&SkySnapshot>, latitude: f64, longitude: f64, now_ms: i64, bn: bool) -> String {
    let hemi = projection_hemisphere(latitude);
    let lst = snapshot.map(|s| s.lst).unwrap_or_else(|| local_sidereal_degrees(now_ms, longitude));
    let mut s = String::with_capacity(18_000);
    let _ = write!(
        s,
        r##"<svg class="astro-svg" viewBox="0 0 640 660" role="img" aria-label="Live planispheric astrolabe from the DE442S ephemeris" shape-rendering="geometricPrecision" text-rendering="geometricPrecision">
<defs>
  <radialGradient id="plateBg" cx="50%" cy="42%" r="68%">
    <stop offset="0%" stop-color="var(--astro-plate)" stop-opacity=".98"/>
    <stop offset="72%" stop-color="var(--astro-plate)" stop-opacity=".88"/>
    <stop offset="100%" stop-color="var(--astro-plate)" stop-opacity=".62"/>
  </radialGradient>
  <radialGradient id="sunGlow" cx="50%" cy="50%" r="50%">
    <stop offset="0%" stop-color="#ffe6a3" stop-opacity=".75"/>
    <stop offset="38%" stop-color="#f6bf58" stop-opacity=".28"/>
    <stop offset="100%" stop-color="#f6bf58" stop-opacity="0"/>
  </radialGradient>
  <radialGradient id="sunDisc" cx="38%" cy="34%" r="72%">
    <stop offset="0%" stop-color="#fff9df"/>
    <stop offset="55%" stop-color="#ffd879"/>
    <stop offset="100%" stop-color="#d99a35"/>
  </radialGradient>
  <radialGradient id="moonDisc" cx="38%" cy="32%" r="75%">
    <stop offset="0%" stop-color="#ffffff"/>
    <stop offset="100%" stop-color="#cfd8e2"/>
  </radialGradient>
  <clipPath id="plateClip"><circle cx="320" cy="326" r="244"/></clipPath>
</defs>
"##
    );

    // Instrument rim and hour ring.
    let _ = write!(
        s,
        r##"<circle cx="{CX}" cy="{CY}" r="{RIM}" fill="none" stroke="var(--accent-line)" stroke-width="1.2"/>
"##,
        CX = CX, CY = CY, RIM = RIM
    );
    let _ = write!(
        s,
        r##"<circle cx="{CX}" cy="{CY}" r="{RIM_IN}" fill="none" stroke="var(--astro-line)" stroke-width=".8"/>
<circle cx="{CX}" cy="{CY}" r="{PLATE_R}" fill="url(#plateBg)" stroke="var(--accent-line)" stroke-width="1.1"/>
<circle cx="{CX}" cy="{CY}" r="{PLATE_R_IN}" fill="none" stroke="var(--astro-line)" stroke-width=".7"/>
"##,
        CX = CX, CY = CY, RIM_IN = RIM - 8.0, PLATE_R = PLATE_R, PLATE_R_IN = PLATE_R + 7.0
    );

    // 1° ticks on the outer rim: every 2° is enough visually, longer each 10° and 30°.
    let mut minor = String::new();
    let mut mid = String::new();
    let mut major = String::new();
    for deg in (0..360).step_by(2) {
        let a = (deg as f64 - 90.0) * RAD;
        let (sin, cos) = a.sin_cos();
        let len = if deg % 30 == 0 { 11.0 } else if deg % 10 == 0 { 7.0 } else { 3.2 };
        let r0 = RIM - 1.0;
        let r1 = RIM - 1.0 - len;
        let seg = format!("M{:.1} {:.1}L{:.1} {:.1}", CX + r0 * cos, CY + r0 * sin, CX + r1 * cos, CY + r1 * sin);
        if deg % 30 == 0 {
            major.push_str(&seg);
        } else if deg % 10 == 0 {
            mid.push_str(&seg);
        } else {
            minor.push_str(&seg);
        }
    }
    let _ = write!(
        s,
        r##"<g fill="none" stroke="var(--muted)" stroke-linecap="round"><path d="{minor}" stroke-width=".6" opacity=".42"/><path d="{mid}" stroke-width=".9" opacity=".6"/><path d="{major}" stroke-width="1.25" opacity=".82"/></g>
"##
    );

    // Hour-angle ring.
    let _ = write!(
        s,
        r##"<circle cx="{CX}" cy="{CY}" r="{RI}" fill="none" stroke="var(--astro-line)" stroke-width="1"/>
<circle cx="{CX}" cy="{CY}" r="{RO}" fill="none" stroke="var(--astro-line)" stroke-width=".8"/>
"##,
        CX = CX, CY = CY, RI = RING_INNER, RO = RING_OUTER
    );
    let mut hour_ticks = String::new();
    for i in 0..72 {
        let deg = i as f64 * 5.0;
        let a = (deg - 90.0) * RAD;
        let (sin, cos) = a.sin_cos();
        let len = if i % 3 == 0 { 6.5 } else { 3.0 };
        let r0 = RING_INNER + 0.8;
        hour_ticks.push_str(&format!("M{:.1} {:.1}L{:.1} {:.1}", CX + r0 * cos, CY + r0 * sin, CX + (r0 + len) * cos, CY + (r0 + len) * sin));
    }
    let _ = write!(s, r##"<path d="{hour_ticks}" fill="none" stroke="var(--muted)" stroke-width=".8" opacity=".55"/>"##);
    for h in (0..24).step_by(2) {
        let deg = h as f64 * 15.0;
        let a = (deg - 90.0) * RAD;
        let r = (RING_INNER + RING_OUTER) / 2.0 + 1.0;
        let x = CX + r * a.cos();
        let y = CY + r * a.sin();
        let label = format!("{h}h");
        let _ = write!(
            s,
            r##"<text x="{x:.1}" y="{y:.1}" fill="var(--muted)" font-size="8.5" text-anchor="middle" dominant-baseline="central" opacity=".8" transform="rotate({deg:.0} {x:.1} {y:.1})">{label}</text>"##
        );
    }

    // Plate: altitude circles and azimuth lines share the horizon transform.
    let mut alt_paths = String::new();
    for alt in (10..=80).step_by(10) {
        let pts: Vec<(f64, f64)> = (0..=90).map(|i| {
            let az = i as f64 * 4.0;
            let (x, y, _) = plate_point_from_horizon(alt as f64, az, latitude, CX, CY, PLATE_R);
            (x, y)
        }).collect();
        alt_paths.push_str(&pstr(&pts, false));
    }
    let mut az_paths = String::new();
    for az in (0..360).step_by(30) {
        let pts: Vec<(f64, f64)> = (0..=30).map(|i| {
            let alt = i as f64 * 3.0;
            let (x, y, _) = plate_point_from_horizon(alt, az as f64, latitude, CX, CY, PLATE_R);
            (x, y)
        }).collect();
        az_paths.push_str(&pstr(&pts, false));
    }
    let horizon: Vec<(f64, f64)> = (0..=180).map(|i| {
        let az = i as f64 * 2.0;
        let (x, y, _) = plate_point_from_horizon(0.0, az, latitude, CX, CY, PLATE_R);
        (x, y)
    }).collect();

    let _ = write!(
        s,
        r##"<g clip-path="url(#plateClip)">
<path d="{alt_paths}" fill="none" stroke="var(--astro-line)" stroke-width=".8" opacity=".9"/>
<path d="{az_paths}" fill="none" stroke="var(--astro-line)" stroke-width=".7" opacity=".72"/>
<path d="M{CX:.1} {top:.1}L{CX:.1} {bottom:.1}" fill="none" stroke="var(--astro-line)" stroke-width=".7" stroke-dasharray="2 5" opacity=".75"/>"##,
        alt_paths = alt_paths, az_paths = az_paths, CX = CX, top = CY - PLATE_R, bottom = CY + PLATE_R
    );

    // Ecliptic, gold and quiet.
    let eps = OBLIQUITY_DEG * RAD;
    let mut ecl = String::new();
    let mut ecl_ticks = String::new();
    for i in 0..=120 {
        let lambda = i as f64 * 3.0;
        let lr = lambda * RAD;
        let dec = (eps.sin() * lr.sin()).asin() * (180.0 / std::f64::consts::PI);
        let ra = norm360((eps.cos() * lr.sin()).atan2(lr.cos()) * (180.0 / std::f64::consts::PI));
        let (x, y, _) = plate_point(dec, norm360(lst - ra), CX, CY, PLATE_R, hemi);
        if i == 0 { let _ = write!(ecl, "M{:.1} {:.1}", x, y); } else { let _ = write!(ecl, "L{:.1} {:.1}", x, y); }
    }
    for month in 0..12 {
        let lambda = month as f64 * 30.0;
        let lr = lambda * RAD;
        let dec = (eps.sin() * lr.sin()).asin() * (180.0 / std::f64::consts::PI);
        let ra = norm360((eps.cos() * lr.sin()).atan2(lr.cos()) * (180.0 / std::f64::consts::PI));
        let (x, y, _) = plate_point(dec, norm360(lst - ra), CX, CY, PLATE_R, hemi);
        if (x - CX).powi(2) + (y - CY).powi(2) < (PLATE_R - 4.0).powi(2) {
            let _ = write!(ecl_ticks, r##"<circle cx="{x:.1}" cy="{y:.1}" r="1.7" fill="var(--gold)" opacity=".85"/>"##);
        }
    }
    let _ = write!(
        s,
        r##"<path d="{ecl}" fill="none" stroke="var(--gold)" stroke-width="1.35" stroke-dasharray="7 5" stroke-linecap="round" opacity=".9"/>{ecl_ticks}
"##
    );

    // Stars on the rete.
    let mut stars_svg = String::new();
    for star in STARS {
        let (x, y, radius) = plate_point(star.dec, norm360(lst - star.ra), CX, CY, PLATE_R, hemi);
        if radius > PLATE_R - 4.0 { continue; }
        let name = if bn { star.bn } else { star.name };
        let _ = write!(
            stars_svg,
            r##"<g><title>{name} · RA {ra:.1}° · Dec {dec:.1}°</title><circle cx="{x:.1}" cy="{y:.1}" r="1.75" fill="var(--astro-star)" opacity=".82"/>"##,
            ra = star.ra, dec = star.dec
        );
        if star.label && radius < PLATE_R - 26.0 {
            let _ = write!(
                stars_svg,
                r##"<text x="{tx:.1}" y="{ty:.1}" fill="var(--muted)" font-size="8.2" opacity=".62" letter-spacing=".2">{name}</text>"##,
                tx = x + 6.0, ty = y - 4.0
            );
        }
        stars_svg.push_str("</g>");
    }

    // Horizon and cardinal points.
    let _ = write!(
        s,
        r##"<path d="{horizon}" fill="none" stroke="var(--astro-horizon)" stroke-width="2.1" stroke-linecap="round"/>"##,
        horizon = pstr(&horizon, false)
    );
    for (az, en, bn_text) in [(0.0, "N", "উ"), (90.0, "E", "পূ"), (180.0, "S", "দ"), (270.0, "W", "প")] {
        let (x, y, r) = plate_point_from_horizon(0.0, az, latitude, CX, CY, PLATE_R);
        if r <= PLATE_R - 6.0 {
            let _ = write!(
                s,
                r##"<text x="{x:.1}" y="{y:.1}" fill="var(--astro-horizon)" font-size="9.5" font-weight="700" text-anchor="middle" dominant-baseline="central" opacity=".9">{}</text>"##,
                if bn { bn_text } else { en }
            );
        }
    }
    s.push_str(&stars_svg);

    // Rule pointing at the Sun's hour angle.
    if let Some(snap) = snapshot {
        let signed = if snap.sun.hour_angle > 180.0 { snap.sun.hour_angle - 360.0 } else { snap.sun.hour_angle };
        let h = signed * hemi * RAD;
        let tip_x = CX + h.sin() * (PLATE_R - 5.0);
        let tip_y = CY - h.cos() * (PLATE_R - 5.0);
        let tail_x = CX - h.sin() * (PLATE_R - 5.0) * 0.82;
        let tail_y = CY + h.cos() * (PLATE_R - 5.0) * 0.82;
        let _ = write!(
            s,
            r##"<path d="M{tail_x:.1} {tail_y:.1}L{tip_x:.1} {tip_y:.1}" stroke="var(--gold)" stroke-width="1.15" stroke-linecap="round" opacity=".64"/>
<path d="M{tip_x:.1} {py1:.1}L{px1:.1} {tip_y:.1}L{tip_x:.1} {py2:.1}L{px2:.1} {tip_y:.1}Z" fill="var(--gold)" opacity=".9"/>"##,
            px1 = tip_x - 4.0, px2 = tip_x + 4.0, py1 = tip_y - 4.0, py2 = tip_y + 4.0
        );
    }

    // Sun, Moon and planets.
    if let Some(snap) = snapshot {
        let sun_p = plate_point(snap.sun.declination, snap.sun.hour_angle, CX, CY, PLATE_R, hemi);
        let moon_p = plate_point(snap.moon.declination, snap.moon.hour_angle, CX, CY, PLATE_R, hemi);
        if sun_p.2 <= PLATE_R - 2.0 {
            let _ = write!(
                s,
                r##"<g><title>Sun · altitude {alt:.1}° · azimuth {az:.1}° · {dist:.4} AU</title>
<circle cx="{x:.1}" cy="{y:.1}" r="30" fill="url(#sunGlow)"/>
<circle cx="{x:.1}" cy="{y:.1}" r="8.2" fill="url(#sunDisc)" stroke="#fff3c9" stroke-width=".8"/>
<text x="{tx:.1}" y="{ty:.1}" fill="var(--gold)" font-size="8.6" letter-spacing="1.4" font-weight="600">SUN</text></g>"##,
                alt = snap.sun.altitude, az = snap.sun.azimuth, dist = snap.sun.distance_au, x = sun_p.0, y = sun_p.1, tx = sun_p.0 + 11.0, ty = sun_p.1 - 8.0
            );
        }
        if moon_p.2 <= PLATE_R - 2.0 {
            let r = 7.4;
            let path = moon_path(moon_p.0, moon_p.1, r, snap.phase.illumination, snap.phase.waxing, latitude < 0.0);
            let _ = write!(
                s,
                r##"<g><title>Moon · altitude {alt:.1}° · azimuth {az:.1}° · {pct:.0}% lit · age {age:.1} d</title>
<circle cx="{x:.1}" cy="{y:.1}" r="26" fill="url(#sunGlow)" opacity=".28"/>
<circle cx="{x:.1}" cy="{y:.1}" r="{r:.1}" fill="#0b1218" stroke="var(--accent-line)" stroke-width=".8"/>
<path d="{path}" fill="url(#moonDisc)"/>
<text x="{tx:.1}" y="{ty:.1}" fill="var(--muted)" font-size="8.2" letter-spacing="1.2" font-weight="600">MOON</text></g>"##,
                alt = snap.moon.altitude, az = snap.moon.azimuth, pct = snap.phase.illumination * 100.0, age = snap.moon_age_days,
                x = moon_p.0, y = moon_p.1, tx = moon_p.0 + 10.0, ty = moon_p.1 + 14.0
            );
        }
        for body in &snap.planets {
            let p = plate_point(body.declination, body.hour_angle, CX, CY, PLATE_R, hemi);
            if p.2 > PLATE_R - 3.0 { continue; }
            let color = planet_color(&body.key);
            let name = if bn {
                match body.key.as_str() { "mercury" => "বুধ", "venus" => "শুক্র", "mars" => "মঙ্গল", "jupiter" => "বৃহস্পতি", "saturn" => "শনি", _ => "" }
            } else {
                match body.key.as_str() { "mercury" => "Mercury", "venus" => "Venus", "mars" => "Mars", "jupiter" => "Jupiter", "saturn" => "Saturn", _ => "" }
            };
            let _ = write!(
                s,
                r##"<g><title>{name} · altitude {alt:.1}° · azimuth {az:.1}° · {dist:.3} AU · {illum:.0}% lit</title><circle cx="{x:.1}" cy="{y:.1}" r="3.4" fill="{color}" opacity=".96"/>"##,
                alt = body.altitude, az = body.azimuth, dist = body.distance_au, illum = body.illumination.unwrap_or(0.0) * 100.0, x = p.0, y = p.1, color = color
            );
            if body.key == "saturn" {
                let _ = write!(s, r##"<ellipse cx="{x:.1}" cy="{y:.1}" rx="6.2" ry="2.1" fill="none" stroke="{color}" stroke-width=".9" opacity=".8" transform="rotate(-18 {x:.1} {y:.1})"/>"##, x = p.0, y = p.1, color = color);
            }
            let _ = write!(s, r##"<text x="{tx:.1}" y="{ty:.1}" fill="var(--muted)" font-size="7.6" opacity=".8">{name}</text></g>"##, tx = p.0 + 6.0, ty = p.1 - 4.5);
        }
        let _ = write!(
            s,
            r##"<circle cx="{CX}" cy="{CY}" r="11" fill="var(--surface)" stroke="var(--accent-line)" stroke-width="1.2"/><circle cx="{CX}" cy="{CY}" r="3.2" fill="var(--accent)"/>"##
        );
    } else {
        let msg = if bn { "এফেমেরিস লোড হচ্ছে…" } else { "Loading DE442S ephemeris…" };
        let _ = write!(
            s,
            r##"<text x="{CX}" y="{CY}" fill="var(--muted)" font-size="13" text-anchor="middle" font-family="var(--font)">{msg}</text>
<circle cx="{CX}" cy="{CY}" r="5" fill="none" stroke="var(--accent)" stroke-width="1.4" stroke-dasharray="18 14"><animateTransform attributeName="transform" type="rotate" from="0 {CX} {CY}" to="360 {CX} {CY}" dur="2.4s" repeatCount="indefinite"/></circle>"##
        );
    }
    s.push_str("</g>");

    // Top fiducial marker and live caption.
    let _ = write!(
        s,
        r##"<path d="M{CX:.0} {m1:.0}L{m2:.0} {m3:.0}L{m4:.0} {m3:.0}Z" fill="var(--accent)" stroke="var(--surface)" stroke-width="1.2" stroke-linejoin="round"/>
<text x="{CX}" y="650" fill="var(--muted)" font-size="8.8" text-anchor="middle" letter-spacing="2.2" font-weight="600">DE442S · JPL · LIVE</text>
</svg>"##,
        m1 = CY - RIM - 16.0, m2 = CX - 6.5, m3 = CY - RIM - 4.0, m4 = CX + 6.5
    );
    s
}

fn moon_path(cx: f64, cy: f64, r: f64, illumination: f64, waxing: bool, mirror: bool) -> String {
    let illum = illumination.clamp(0.0, 1.0);
    let rx = r * (1.0 - 2.0 * illum).abs();
    let wax = if mirror { !waxing } else { waxing };
    let (outer_sweep, inner_sweep) = if wax { (1, if illum > 0.5 { 1 } else { 0 }) } else { (0, if illum > 0.5 { 0 } else { 1 }) };
    format!(
        "M{:.2} {:.2}A{:.2} {:.2} 0 0 {} {:.2} {:.2}A{:.2} {:.2} 0 0 {} {:.2} {:.2}Z",
        cx, cy - r, r, r, outer_sweep, cx, cy + r, rx, r, inner_sweep, cx, cy - r
    )
}

fn arc_path(cx: f64, cy: f64, r: f64, start_deg: f64, end_deg: f64) -> String {
    let a0 = (start_deg - 90.0) * RAD;
    let a1 = (end_deg - 90.0) * RAD;
    let x0 = cx + r * a0.cos();
    let y0 = cy + r * a0.sin();
    let x1 = cx + r * a1.cos();
    let y1 = cy + r * a1.sin();
    let large = if (end_deg - start_deg).abs() > 180.0 { 1 } else { 0 };
    format!("M{:.2} {:.2}A{:.2} {:.2} 0 {} 1 {:.2} {:.2}", x0, y0, r, r, large, x1, y1)
}

/// Concentric progress rings, inner to outer: Fard centre, Sunnah, Nafl,
/// voluntary (striped), seasonal. Diameter stays fixed when the outer ring appears.
pub fn progress_svg(layers: &[RingLayer], show_labels: bool) -> String {
    let mut s = String::with_capacity(6000);
    let _ = write!(
        s,
        r##"<svg class="rings-svg" viewBox="0 0 224 224" role="img" aria-label="Prayer completion progress" shape-rendering="geometricPrecision"><defs><pattern id="ringStripes" patternUnits="userSpaceOnUse" width="9" height="9" patternTransform="rotate(45)"><rect width="9" height="9" fill="#c8102e"/><rect width="4" height="9" fill="#15171a"/></pattern></defs>"##
    );
    let specs = [(Layer::Fard, 34.0, 13.0), (Layer::Sunnah, 52.0, 11.0), (Layer::Nafl, 70.0, 10.0), (Layer::Voluntary, 87.0, 10.0), (Layer::Seasonal, 102.0, 8.0)];
    let all_complete = !layers.is_empty() && layers.iter().all(|l| !l.items.is_empty() && l.items.iter().all(|(_, d)| *d));
    for layer in layers {
        let Some((_, radius, width)) = specs.iter().find(|(l, _, _)| *l == layer.layer) else { continue };
        let n = layer.items.len();
        if n == 0 { continue; }
        if layer.layer == Layer::Fard && layer.items.iter().all(|(_, d)| *d) {
            let _ = write!(s, r##"<circle cx="112" cy="112" r="34" fill="var(--fard)"/>"##);
            continue;
        }
        let gap = if n <= 1 { 0.0 } else { (360.0 / n as f64 * 0.22).min(7.0) };
        let span = 360.0 / n as f64;
        for (i, (_, done)) in layer.items.iter().enumerate() {
            let start = i as f64 * span + gap / 2.0;
            let end = (i + 1) as f64 * span - gap / 2.0;
            let color = if layer.layer == Layer::Voluntary { "url(#ringStripes)" } else { layer.layer.color() };
            let _ = write!(
                s,
                r##"<path d="{}" fill="none" stroke="{}" stroke-width="{}" stroke-linecap="butt" opacity="{}"/>"##,
                arc_path(112.0, 112.0, *radius, start, end), color, width, if *done { 1.0 } else { 0.2 }
            );
        }
    }
    if all_complete {
        let _ = write!(
            s,
            r##"<text x="112" y="116" text-anchor="middle" font-family="'Aref Ruqaa', serif" font-size="17" font-weight="700" fill="#1c8a57">الحمد لله</text>"##
        );
    } else {
        let (done, total) = layers.first().map(|l| (l.items.iter().filter(|(_, d)| *d).count(), l.items.len())).unwrap_or((0, 5));
        let text = format!("{done}/{total}");
        let _ = write!(
            s,
            r##"<text x="112" y="112" text-anchor="middle" font-size="19" font-weight="750" fill="var(--fard)" dominant-baseline="central">{text}</text>"##
        );
    }
    if show_labels {
        let _ = write!(s, r##"<circle cx="112" cy="112" r="108" fill="none" stroke="var(--line)" stroke-width=".8"/>"##);
    }
    s.push_str("</svg>");
    s
}

/// A tiny weekly ring for one day: five Fard dots and a Nafl ring fraction.
pub fn mini_day_svg(day: &crate::schedule::WeekDay) -> String {
    let mut s = String::from(r##"<svg class="mini-day-svg" viewBox="0 0 44 44" shape-rendering="geometricPrecision">"##);
    s.push_str(r##"<circle cx="22" cy="22" r="16" fill="none" stroke="var(--nafl)" stroke-width="3.4" opacity=".16"/>"##);
    let frac = if day.nafl_total > 0 { day.nafl_done as f64 / day.nafl_total as f64 } else { 0.0 };
    if frac > 0.0 {
        let end = 360.0 * frac;
        let _ = write!(s, r##"<path d="{}" fill="none" stroke="var(--nafl)" stroke-width="3.4"/>"##, arc_path(22.0, 22.0, 16.0, 0.0, (end - 0.01).max(0.1)));
    }
    for (i, done) in day.fard.iter().take(5).enumerate() {
        let angle = (i as f64 * 72.0 - 90.0) * RAD;
        let x = 22.0 + 7.2 * angle.cos();
        let y = 22.0 + 7.2 * angle.sin();
        let _ = write!(s, r##"<circle cx="{:.1}" cy="{:.1}" r="3.4" fill="var(--fard)" opacity="{}"/>"##, x, y, if *done { 1.0 } else { 0.18 });
    }
    s.push_str("</svg>");
    s
}
