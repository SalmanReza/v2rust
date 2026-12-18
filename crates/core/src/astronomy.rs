//! Shared astronomical maths. The prayer engine uses the standard low-precision
//! solar series; the observatory astrolabe uses the DE442S kernel in
//! `ephemeris.rs`, with the same projection and horizon transforms here.

pub const RAD: f64 = std::f64::consts::PI / 180.0;
pub const DEG: f64 = 180.0 / std::f64::consts::PI;
pub const OBLIQUITY_DEG: f64 = 23.4392911;
pub const AU_KM: f64 = 149_597_870.7;
pub const J2000: f64 = 2_451_545.0;

pub fn norm360(value: f64) -> f64 {
    let r = value % 360.0;
    if r < 0.0 {
        r + 360.0
    } else {
        r
    }
}

pub fn clamp(value: f64, lo: f64, hi: f64) -> f64 {
    value.max(lo).min(hi)
}

pub fn julian_day_from_ms(utc_ms: i64) -> f64 {
    utc_ms as f64 / 86_400_000.0 + 2_440_587.5
}

pub fn utc_ms_from_jd(jd: f64) -> i64 {
    ((jd - 2_440_587.5) * 86_400_000.0).round() as i64
}

/// Greenwich mean sidereal time in degrees from the UT1/UTC Julian day.
pub fn gmst_degrees(utc_ms: i64) -> f64 {
    let n = julian_day_from_ms(utc_ms) - J2000;
    let gmst_hours = 18.697_374_558 + 24.065_709_824_419_08 * n;
    norm360(gmst_hours * 15.0)
}

/// Local sidereal angle in degrees (original astrolabe series).
pub fn local_sidereal_degrees(utc_ms: i64, longitude: f64) -> f64 {
    norm360(gmst_degrees(utc_ms) + longitude)
}

/// Standard low-precision solar position used by the prayer-time engine.
/// Returns (declination radians, equation of time in hours).
pub fn sun_position_low(julian_day: f64) -> (f64, f64) {
    let days = julian_day - J2000;
    let mean_anomaly = norm360(357.529 + 0.985_600_28 * days) * RAD;
    let mean_longitude = norm360(280.459 + 0.985_647_36 * days);
    let longitude = norm360(
        mean_longitude + 1.915 * mean_anomaly.sin() + 0.020 * (2.0 * mean_anomaly).sin(),
    ) * RAD;
    let obliquity = (23.439 - 0.000_000_36 * days) * RAD;
    let declination = (obliquity.sin() * longitude.sin()).asin();
    let right_ascension = norm360(
        (obliquity.cos() * longitude.sin()).atan2(longitude.cos()) * DEG,
    );
    let mut equation_of_time = mean_longitude / 15.0 - right_ascension / 15.0;
    while equation_of_time > 12.0 {
        equation_of_time -= 24.0;
    }
    while equation_of_time < -12.0 {
        equation_of_time += 24.0;
    }
    (declination, equation_of_time)
}

/// Equatorial coordinates from topocentric altitude and azimuth.
/// Azimuth is degrees from north, clockwise. Hour angle is normalised to 0..360.
pub fn equatorial_from_altaz(altitude: f64, azimuth: f64, latitude: f64) -> (f64, f64) {
    let a = altitude * RAD;
    let az = azimuth * RAD;
    let phi = latitude * RAD;
    let sin_dec = (phi.sin() * a.sin() + phi.cos() * a.cos() * az.cos()).clamp(-1.0, 1.0);
    let dec = sin_dec.asin();
    let y = -a.cos() * az.sin();
    let x = a.sin() * phi.cos() - a.cos() * az.cos() * phi.sin();
    let hour_angle = y.atan2(x);
    (dec * DEG, norm360(hour_angle * DEG))
}

/// Topocentric altitude and azimuth (degrees; azimuth from north through east).
pub fn alt_az_from_equatorial(right_ascension: f64, declination: f64, lst: f64, latitude: f64) -> (f64, f64, f64) {
    let hour_angle = norm360(lst - right_ascension);
    let h = hour_angle * RAD;
    let phi = latitude * RAD;
    let d = declination * RAD;
    let alt = (phi.sin() * d.sin() + phi.cos() * d.cos() * h.cos()).clamp(-1.0, 1.0).asin() * DEG;
    let az = norm360((-h.sin()).atan2(d.tan() * phi.cos() - phi.sin() * h.cos()) * DEG);
    (alt, az, hour_angle)
}

/// Hemisphere sign used by the planispheric plate.
pub fn projection_hemisphere(latitude: f64) -> f64 {
    if latitude < 0.0 { -1.0 } else { 1.0 }
}

/// Stereographic radius, 1 at the tropic of Capricorn.
pub fn plate_radius_of(declination: f64, obliquity: f64, hemisphere: f64) -> f64 {
    let sign = if hemisphere < 0.0 { -1.0 } else { 1.0 };
    let r = ((45.0 - sign * declination / 2.0) * RAD).tan();
    let cap = ((45.0 + obliquity / 2.0) * RAD).tan();
    if !r.is_finite() || r < 0.0 { 0.0 } else { r / cap }
}

/// Plate point for a declination and hour angle. The meridian is vertical, upper
/// culmination at the top and west to the right, so the sky turns clockwise.
pub fn plate_point(declination: f64, hour_angle_deg: f64, cx: f64, cy: f64, plate_r: f64, hemisphere: f64) -> (f64, f64, f64) {
    let sign = if hemisphere < 0.0 { -1.0 } else { 1.0 };
    let raw = plate_radius_of(declination, OBLIQUITY_DEG, sign);
    let scaled = if raw.is_finite() { raw.max(0.0) } else { 0.0 } * plate_r;
    let signed = if hour_angle_deg > 180.0 { hour_angle_deg - 360.0 } else { hour_angle_deg };
    let h = signed * sign * RAD;
    (cx + scaled * h.sin(), cy - scaled * h.cos(), scaled)
}

/// Plate point of an altitude and azimuth through the horizon transform.
pub fn plate_point_from_horizon(altitude: f64, azimuth: f64, latitude: f64, cx: f64, cy: f64, plate_r: f64) -> (f64, f64, f64) {
    let (dec, hour_angle) = equatorial_from_altaz(altitude, azimuth, latitude);
    plate_point(dec, hour_angle, cx, cy, plate_r, projection_hemisphere(latitude))
}

/// Ecliptic longitude/latitude for a date, used by the astrolabe and eclipse estimate.
pub fn obliquity_deg(utc_ms: i64) -> f64 {
    let t = (julian_day_from_ms(utc_ms) - J2000) / 36_525.0;
    23.439_291_1 - 0.013_004_2 * t - 1.64e-7 * t * t + 5.04e-7 * t * t * t
}

/// Equatorial (RA, Dec) to ecliptic longitude and latitude, degrees.
pub fn equatorial_to_ecliptic(ra_deg: f64, dec_deg: f64, obliquity_deg: f64) -> (f64, f64) {
    let ra = ra_deg * RAD;
    let dec = dec_deg * RAD;
    let eps = obliquity_deg * RAD;
    let sin_beta = (dec.sin() * eps.cos() - dec.cos() * eps.sin() * ra.sin()).clamp(-1.0, 1.0);
    let beta = sin_beta.asin();
    let y = ra.sin() * eps.cos() + (dec / ra.cos().max(1e-12)).tan() * eps.sin();
    let lambda = y.atan2(ra.cos());
    (norm360(lambda * DEG), beta * DEG)
}

/// Ecliptic latitude only (degrees), from a GCRS unit vector.
pub fn ecliptic_latitude_from_vector(v: [f64; 3], utc_ms: i64) -> f64 {
    let norm = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if norm <= 0.0 {
        return 0.0;
    }
    let ra = norm360(v[1].atan2(v[0]) * DEG);
    let dec = (v[2] / norm).clamp(-1.0, 1.0).asin() * DEG;
    equatorial_to_ecliptic(ra, dec, obliquity_deg(utc_ms)).1
}

/// Illuminated fraction and phase angle for three bodies, given the vectors
/// body->sun and body->observer. Returns (illumination, phase angle degrees).
pub fn phase_illumination(body_to_sun: [f64; 3], body_to_observer: [f64; 3]) -> (f64, f64) {
    let ds = (body_to_sun[0].powi(2) + body_to_sun[1].powi(2) + body_to_sun[2].powi(2)).sqrt();
    let de = (body_to_observer[0].powi(2) + body_to_observer[1].powi(2) + body_to_observer[2].powi(2)).sqrt();
    if ds <= 0.0 || de <= 0.0 {
        return (0.0, 0.0);
    }
    let cos = (body_to_sun[0] * body_to_observer[0]
        + body_to_sun[1] * body_to_observer[1]
        + body_to_sun[2] * body_to_observer[2])
        / (ds * de);
    let cos = clamp(cos, -1.0, 1.0);
    let phase = cos.acos() * DEG;
    ((1.0 + cos) / 2.0, phase)
}

pub fn angular_diameter_deg(radius_km: f64, distance_km: f64) -> f64 {
    if !(distance_km > radius_km) {
        return 0.0;
    }
    2.0 * (radius_km / distance_km).min(1.0).asin() * DEG
}

pub fn angular_separation_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    let na = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let nb = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
    if na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    let cos = clamp((a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (na * nb), -1.0, 1.0);
    cos.acos() * DEG
}
