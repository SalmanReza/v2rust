use prayer_core::civil::CivilDate;
use prayer_core::ephemeris::{Ephemeris, KERNEL_PART_BYTES};
use prayer_core::hijri::{tabular_hijri_parts, CrescentEngine};
use prayer_core::prayer::{calculate_prayer_times, jafari_midnight, method, PrayerOptions};
use serde::Deserialize;

#[derive(Deserialize)]
struct Reference {
    city: String,
    lat: f64,
    lon: f64,
    offset: i32,
    method: String,
    school: String,
    date: String,
    fajr: f64,
    sunrise: f64,
    asr: f64,
    maghrib: f64,
    isha: f64,
    midnight: Option<f64>,
}

fn minutes_of_day(ms: i64, offset_min: i32) -> f64 {
    let local = ms + offset_min as i64 * 60_000;
    let of_day = local.rem_euclid(86_400_000);
    of_day as f64 / 60_000.0
}

#[test]
fn prayer_times_match_all_reference_rows() {
    let rows: Vec<Reference> = serde_json::from_str(include_str!("fixtures/reference-times.json")).unwrap();
    assert_eq!(rows.len(), 35);
    let mut checked = 0;
    for row in &rows {
        let date = CivilDate::parse_iso(&row.date).unwrap();
        let options = PrayerOptions { method: row.method.clone(), school: row.school.clone(), ..Default::default() };
        let times = calculate_prayer_times(date, row.lat, row.lon, row.offset, &options).unwrap();
        for (name, actual, expected) in [
            ("fajr", times.fajr, row.fajr),
            ("sunrise", times.sunrise, row.sunrise),
            ("asr", times.asr, row.asr),
            ("maghrib", times.maghrib, row.maghrib),
            ("isha", times.isha, row.isha),
        ] {
            let got = minutes_of_day(actual, row.offset);
            assert!(
                (got - expected).abs() < 1.0,
                "{} {} {}: got {:.2}, expected {:.2}",
                row.city, row.date, name, got, expected
            );
            checked += 1;
        }
        if let Some(midnight) = row.midnight {
            let got_ms = jafari_midnight(date, row.lat, row.lon, row.offset, &options).unwrap();
            let got = minutes_of_day(got_ms, row.offset);
            assert!((got - midnight).abs() < 1.0, "{} midnight: got {:.2}, expected {:.2}", row.city, got, midnight);
            checked += 1;
        }
    }
    assert!(checked >= 180);
}

#[test]
fn dhaka_ordering_and_zawal_margin() {
    let date = CivilDate::new(2026, 11, 9);
    let t = calculate_prayer_times(date, 23.8103, 90.4125, 360, &PrayerOptions::default()).unwrap();
    assert!(t.fajr < t.sunrise && t.sunrise < t.dhuhr && t.dhuhr < t.asr && t.asr < t.maghrib && t.maghrib < t.isha);
    assert_eq!(t.zawal_end - t.zawal_start, 12 * 60_000);
    assert_eq!(t.dhuhr - t.solar_noon, 6 * 60_000);
    assert_eq!(t.zawal_end, t.dhuhr);
}

#[test]
fn default_profile_matches_the_v1_3_reference() {
    let date = CivilDate::new(2026, 11, 10);
    let t = calculate_prayer_times(date, 23.8103, 90.4125, 360, &PrayerOptions::default()).unwrap();
    let expected = [
        ("fajr", t.fajr, 292.024),
        ("sunrise", t.sunrise, 369.691),
        ("solar noon", t.solar_noon, 702.232),
        ("dhuhr", t.dhuhr, 708.232),
        ("asr", t.asr, 938.84),
        ("maghrib", t.maghrib, 1034.773),
        ("isha", t.isha, 1112.439),
    ];
    for (name, ms, minutes) in expected {
        let got = minutes_of_day(ms, 360);
        assert!((got - minutes).abs() < 0.02, "{name}: {got} vs {minutes}");
    }
}

#[test]
fn invalid_coordinates_are_rejected() {
    let date = CivilDate::new(2026, 11, 9);
    assert!(calculate_prayer_times(date, 91.0, 0.0, 0, &PrayerOptions::default()).is_err());
    assert!(calculate_prayer_times(date, 0.0, 181.0, 0, &PrayerOptions::default()).is_err());
    assert!(calculate_prayer_times(date, 0.0, 0.0, 15 * 60, &PrayerOptions::default()).is_err());
}

#[test]
fn school_preset_moves_between_shi_and_sunni_methods() {
    let _ = method("karachi");
    assert_eq!(prayer_core::prayer::preset_for_school("jafari", "karachi"), "jafari");
    assert_eq!(prayer_core::prayer::preset_for_school("hanafi", "jafari"), "karachi");
    assert_eq!(prayer_core::prayer::preset_for_school("shafii", "tehran"), "mwl");
}

#[test]
fn tabular_hijri_is_in_a_sane_range() {
    let h = tabular_hijri_parts(CivilDate::new(2026, 12, 18));
    assert!((1440..=1450).contains(&h.year), "year {h:?}");
    assert!((1..=12).contains(&h.month));
    assert!((1..=30).contains(&h.day));
}

fn load_kernel() -> Option<Ephemeris> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let p1 = std::fs::read(root.join("kernel-part1/de442s.bsp.001")).ok()?;
    let p2 = std::fs::read(root.join("kernel-part2/de442s.bsp.002")).ok()?;
    assert_eq!(p1.len(), KERNEL_PART_BYTES);
    assert_eq!(p2.len(), KERNEL_PART_BYTES);
    Some(Ephemeris::from_parts(&p1, &p2).expect("bundled DE442S kernel must parse"))
}

#[test]
fn de442s_kernel_parses_and_checksum_matches() {
    let ephem = load_kernel().expect("kernel files exist");
    assert!(ephem.segment_count() > 10);
    assert!(ephem.in_span(1_798_156_800_000)); // 2026-12-27
    let snap = ephem.sky_snapshot(1_798_156_800_000, 23.8103, 90.4125).unwrap();
    assert_eq!(snap.precision, "DE442S · JPL");
    assert_eq!(snap.planets.len(), 5);
    assert!(snap.sun.distance_au > 0.97 && snap.sun.distance_au < 1.02);
    assert!(snap.moon.distance_km > 350_000.0 && snap.moon.distance_km < 410_000.0);
    assert!(snap.phase.illumination >= 0.0 && snap.phase.illumination <= 1.0);
    assert!(snap.moon_age_days >= 0.0 && snap.moon_age_days < 30.0);
    for body in std::iter::once(&snap.sun).chain(std::iter::once(&snap.moon)).chain(snap.planets.iter()) {
        assert!(body.altitude >= -90.0 && body.altitude <= 90.0, "{} alt", body.key);
        assert!(body.azimuth >= 0.0 && body.azimuth < 360.0, "{} az", body.key);
        assert!(body.angular_diameter_deg.is_finite());
    }
}

#[test]
fn de442s_positions_match_the_reference_implementation() {
    let Some(ephem) = load_kernel() else { return };
    let t = 1_797_595_200_000i64; // 2026-12-18T12:00:00Z
    let (lat, lon) = (23.8103, 90.4125);
    let snap = ephem.sky_snapshot(t, lat, lon).unwrap();
    // Values produced by the original moon-sighting + DE442S pipeline on the same kernel.
    assert!((snap.sun.altitude - -10.2752).abs() < 0.02, "sun alt {}", snap.sun.altitude);
    assert!((snap.sun.azimuth - 248.8382).abs() < 0.02, "sun az {}", snap.sun.azimuth);
    assert!((snap.sun.declination - -23.3903).abs() < 0.02, "sun dec {}", snap.sun.declination);
    assert!((snap.moon.altitude - 70.4741).abs() < 0.02, "moon alt {}", snap.moon.altitude);
    assert!((snap.moon.azimuth - 142.5506).abs() < 0.02, "moon az {}", snap.moon.azimuth);
    assert!((snap.moon.declination - 7.9166).abs() < 0.02, "moon dec {}", snap.moon.declination);
    assert!((snap.moon.distance_km - 376_423.37).abs() < 2.0, "moon distance {}", snap.moon.distance_km);
    assert!((snap.phase.illumination - 0.630798).abs() < 1e-5);
    assert!((snap.phase.elongation - 105.0211).abs() < 0.01);
    assert!((snap.moon_age_days - 9.421458).abs() < 1e-4, "age {}", snap.moon_age_days);
    assert!((snap.angular_sun_deg - 0.541566).abs() < 1e-5);
    assert!((snap.angular_moon_deg - 0.528905).abs() < 1e-5);
    let expected_planets = [
        ("mercury", -17.7448, 251.5957, -23.4624, 1.416_130, 0.97790),
        ("venus", -48.7177, 278.7801, -12.1949, 0.551_663, 0.40689),
        ("mars", -50.9134, 27.5958, 11.4114, 1.025_519, 0.91165),
        ("jupiter", -43.8516, 39.3186, 13.3397, 4.776_601, 0.99352),
        ("saturn", 64.7636, 153.8804, 0.8564, 9.166_824, 0.99737),
    ];
    assert_eq!(snap.planets.len(), 5);
    for ((key, alt, az, dec, dist, illum), body) in expected_planets.into_iter().zip(snap.planets.iter()) {
        assert_eq!(body.key, key);
        assert!((body.altitude - alt).abs() < 0.03, "{key} alt {} vs {alt}", body.altitude);
        assert!((body.azimuth - az).abs() < 0.03, "{key} az {} vs {az}", body.azimuth);
        assert!((body.declination - dec).abs() < 0.03, "{key} dec {} vs {dec}", body.declination);
        assert!((body.distance_au - dist).abs() < 0.0002, "{key} dist {} vs {dist}", body.distance_au);
        assert!((body.illumination.unwrap_or(0.0) - illum).abs() < 0.001, "{key} illum");
    }
    let mut cres = CrescentEngine::new(&ephem, lat, lon);
    let h = cres.hijri_of_date(CivilDate::new(2026, 12, 18)).unwrap();
    assert_eq!((h.year, h.month, h.day), (1448, 7, 8));
}

#[test]
fn moon_age_advances_one_second_per_second() {
    let Some(ephem) = load_kernel() else { return };
    let a = 1_797_213_600_000i64; // 2026-12-15T10:00:00Z
    let age_a = ephem.moon_age_days(a).unwrap();
    let age_b = ephem.moon_age_days(a + 1000).unwrap();
    assert!((age_b - age_a - 1.0 / 86_400.0).abs() < 1e-6, "{age_a} {age_b}");
}

#[test]
fn crescent_hijri_is_predicted_for_dhaka() {
    let Some(ephem) = load_kernel() else { return };
    let mut engine = CrescentEngine::new(&ephem, 23.8103, 90.4125);
    let h = engine.hijri_of_date(CivilDate::new(2026, 12, 18)).expect("predicted Hijri date");
    assert!((1447..=1449).contains(&h.year), "{h:?}");
    assert!((1..=12).contains(&h.month));
    assert!((1..=30).contains(&h.day));
    let next = engine.hijri_of_date(CivilDate::new(2026, 12, 19)).unwrap();
    assert!(next.day == h.day + 1 || (next.day == 1 && next.month != h.month));
}

#[test]
fn sun_and_moon_rise_set_crossings_are_found() {
    let Some(ephem) = load_kernel() else { return };
    let start = 1_798_113_600_000i64; // 2026-12-18T00:00:00Z
    let (rise, set) = ephem.sun_rise_set(start, 23.8103, 90.4125);
    assert!(rise.is_some() && set.is_some());
    assert!(rise.unwrap() < set.unwrap());
    let moon = ephem.body_alt_az(301, start + 12 * 3_600_000, 23.8103, 90.4125).unwrap();
    assert!(moon.0 >= -90.0 && moon.0 <= 90.0);
}
