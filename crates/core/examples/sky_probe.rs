use prayer_core::civil::CivilDate;
use prayer_core::ephemeris::Ephemeris;
use prayer_core::hijri::CrescentEngine;

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let p1 = std::fs::read(root.join("kernel-part1/de442s.bsp.001")).unwrap();
    let p2 = std::fs::read(root.join("kernel-part2/de442s.bsp.002")).unwrap();
    let ephem = Ephemeris::from_parts(&p1, &p2).unwrap();
    let t = 1_797_595_200_000i64; // 2026-12-18T12:00:00Z
    let lat = 23.8103;
    let lon = 90.4125;
    let snap = ephem.sky_snapshot(t, lat, lon).unwrap();
    println!("sun alt {:.4} az {:.4} dec {:.4} ha {:.4}", snap.sun.altitude, snap.sun.azimuth, snap.sun.declination, snap.sun.hour_angle);
    println!("moon alt {:.4} az {:.4} dec {:.4} ha {:.4} dist {:.1}", snap.moon.altitude, snap.moon.azimuth, snap.moon.declination, snap.moon.hour_angle, snap.moon.distance_km);
    println!("phase illum {:.6} waxing {} elong {:.4}", snap.phase.illumination, snap.phase.waxing, snap.phase.elongation);
    println!("age {:.6}", snap.moon_age_days);
    println!("diam sun {:.6} moon {:.6}", snap.angular_sun_deg, snap.angular_moon_deg);
    for p in &snap.planets {
        println!("{} alt {:.3} az {:.3} dec {:.3} ha {:.3} distAU {:.6} ang {:.6} illum {:.5}", p.key, p.altitude, p.azimuth, p.declination, p.hour_angle, p.distance_au, p.angular_diameter_deg, p.illumination.unwrap_or(0.0));
    }
    let mut eng = CrescentEngine::new(&ephem, lat, lon);
    println!("hijri {:?}", eng.hijri_of_day(CivilDate::new(2026, 12, 18).days_since_epoch()));
    let (rise, set) = ephem.sun_rise_set(1_797_379_200_000i64, lat, lon); // 2026-12-18T00:00Z? check
    println!("sun rise/set {:?} {:?}", rise.map(|v| (v as f64) / 1000.0), set.map(|v| (v as f64) / 1000.0));
}
