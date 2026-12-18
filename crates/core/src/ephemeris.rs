//! JPL DE442S SPK reader and real-time sky calculations.
//!
//! The binary kernel ships in two parts. This reader joins them, checks the
//! joined length and SHA-256, parses the DAF/SPK summary records, evaluates
//! Chebyshev position segments (types 2 and 3), and chains the segments for
//! geocentric Sun, Moon and planet vectors. All positions are computed locally.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::astronomy::{
    angular_diameter_deg, angular_separation_deg, clamp, ecliptic_latitude_from_vector,
    equatorial_from_altaz, local_sidereal_degrees, norm360, phase_illumination, DEG, J2000, RAD,
};
use crate::civil::{DAY_MS, MINUTE_MS};
use crate::nut::NUT_2000B;

pub const KERNEL_BYTES: usize = 32_701_440;
pub const KERNEL_PART_BYTES: usize = 16_350_720;
pub const KERNEL_SHA256: &str = "54d97562a5b094d298b1b8eafa5a2e17e3e010ce85e1a366d07f003ad159323c";
pub const KERNEL_FIRST_MS: i64 = -3_849_292_800_000; // 1849-12-27T00:00:00Z
pub const KERNEL_LAST_MS: i64 = 5_682_384_000_000; // 2150-01-21T00:00:00Z

pub const NAIF_SSB: i32 = 0;
pub const NAIF_MERCURY: i32 = 1;
pub const NAIF_VENUS: i32 = 2;
pub const NAIF_EMB: i32 = 3;
pub const NAIF_MARS: i32 = 4;
pub const NAIF_JUPITER: i32 = 5;
pub const NAIF_SATURN: i32 = 6;
pub const NAIF_SUN: i32 = 10;
pub const NAIF_MOON: i32 = 301;
pub const NAIF_EARTH: i32 = 399;

const DAF_RECORD_SIZE: usize = 1024;
const BYTES_PER_DOUBLE: usize = 8;
const SUN_RADIUS_KM: f64 = 695_700.0;
const MOON_RADIUS_KM: f64 = 1_737.4;
const EARTH_RADIUS_KM: f64 = 6_378.137;
const WGS84_E2: f64 = 0.006_694_379_990_141_316;
const HORIZON_DEG: f64 = -0.8333;

pub const PLANET_KEYS: [&str; 5] = ["mercury", "venus", "mars", "jupiter", "saturn"];

#[derive(Clone, Debug)]
struct Segment {
    target: i32,
    center: i32,
    data_type: i32,
    start_et: f64,
    end_et: f64,
    data_offset: usize,
    data_size: usize,
}

#[derive(Clone, Debug)]
pub struct Ephemeris {
    data: Vec<u8>,
    segments: Vec<Segment>,
    little_endian: bool,
}

impl Ephemeris {
    /// Join the two bundled kernel parts and validate the joined file.
    pub fn from_parts(part1: &[u8], part2: &[u8]) -> Result<Self, String> {
        if part1.len() != KERNEL_PART_BYTES || part2.len() != KERNEL_PART_BYTES {
            return Err(format!(
                "Ephemeris parts have unexpected size ({} and {} bytes)",
                part1.len(),
                part2.len()
            ));
        }
        let mut data = Vec::with_capacity(KERNEL_BYTES);
        data.extend_from_slice(part1);
        data.extend_from_slice(part2);
        if data.len() != KERNEL_BYTES {
            return Err("Ephemeris join size mismatch".into());
        }
        let digest = Sha256::digest(&data);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if hex != KERNEL_SHA256 {
            return Err("Ephemeris checksum mismatch".into());
        }
        Self::from_bytes(data)
    }

    pub fn from_bytes(data: Vec<u8>) -> Result<Self, String> {
        if data.len() < DAF_RECORD_SIZE * 2 {
            return Err("Ephemeris file is too short".into());
        }
        let mut little_endian = true;
        let mut nd = read_i32(&data, 8, true);
        if !(1..=100).contains(&nd) {
            nd = read_i32(&data, 8, false);
            little_endian = false;
        }
        if !(1..=100).contains(&nd) {
            return Err("Ephemeris has an invalid DAF file record".into());
        }
        let ni = read_i32(&data, 12, little_endian);
        let fward = read_i32(&data, 76, little_endian);
        if !(1..=1000).contains(&ni) || fward <= 0 {
            return Err("Ephemeris summary record is invalid".into());
        }
        let summary_bytes = nd as usize * BYTES_PER_DOUBLE + ni as usize * 4;
        let mut segments = Vec::new();
        let mut record_num = fward;
        let mut guard = 0;
        while record_num != 0 && guard < 100_000 {
            guard += 1;
            let rec_offset = (record_num as usize - 1).checked_mul(DAF_RECORD_SIZE).ok_or("Bad record offset")?;
            if rec_offset + 24 > data.len() {
                return Err("Ephemeris summary record is outside the file".into());
            }
            let next_record = read_f64(&data, rec_offset, little_endian).round() as i32;
            let n_summaries = read_f64(&data, rec_offset + 16, little_endian).round().max(0.0) as usize;
            let mut offset = rec_offset + 24;
            for _ in 0..n_summaries {
                if offset + summary_bytes > data.len() {
                    break;
                }
                let start_et = read_f64(&data, offset, little_endian);
                let end_et = read_f64(&data, offset + 8, little_endian);
                offset += nd as usize * BYTES_PER_DOUBLE;
                let target = read_i32(&data, offset, little_endian);
                let center = read_i32(&data, offset + 4, little_endian);
                let _frame = read_i32(&data, offset + 8, little_endian);
                let data_type = read_i32(&data, offset + 12, little_endian);
                let begin_addr = read_i32(&data, offset + 16, little_endian);
                let end_addr = read_i32(&data, offset + 20, little_endian);
                offset += ni as usize * 4;
                if begin_addr > 0 && end_addr >= begin_addr {
                    segments.push(Segment {
                        target,
                        center,
                        data_type,
                        start_et,
                        end_et,
                        data_offset: (begin_addr as usize - 1) * BYTES_PER_DOUBLE,
                        data_size: (end_addr - begin_addr + 1) as usize,
                    });
                }
            }
            record_num = next_record;
        }
        if segments.is_empty() {
            return Err("Ephemeris contains no SPK segments".into());
        }
        Ok(Self { data, segments, little_endian })
    }

    pub fn segment_count(&self) -> usize {
        self.segments.len()
    }

    pub fn in_span(&self, utc_ms: i64) -> bool {
        (KERNEL_FIRST_MS..=KERNEL_LAST_MS).contains(&utc_ms)
    }

    fn find_segment(&self, target: i32, center: i32, et: f64) -> Option<&Segment> {
        self.segments
            .iter()
            .find(|s| s.target == target && s.center == center && et >= s.start_et && et <= s.end_et)
    }

    fn evaluate_segment(&self, seg: &Segment, et: f64) -> Result<[f64; 3], String> {
        match seg.data_type {
            2 => self.evaluate_type2(seg, et),
            3 => self.evaluate_type3(seg, et),
            other => Err(format!("Unsupported SPK segment type {other}")),
        }
    }

    fn evaluate_type2(&self, seg: &Segment, et: f64) -> Result<[f64; 3], String> {
        let end_offset = seg.data_offset + seg.data_size * BYTES_PER_DOUBLE;
        if end_offset < seg.data_offset + 32 || end_offset > self.data.len() {
            return Err("SPK type 2 segment is outside the file".into());
        }
        let le = self.little_endian;
        let n = read_f64(&self.data, end_offset - 8, le);
        let rsize = read_f64(&self.data, end_offset - 16, le);
        let intlen = read_f64(&self.data, end_offset - 24, le);
        let init = read_f64(&self.data, end_offset - 32, le);
        let n_coeffs = ((rsize - 2.0) / 3.0).round() as usize;
        if n_coeffs == 0 || intlen <= 0.0 {
            return Err("SPK type 2 segment has invalid metadata".into());
        }
        let mut rec_idx = ((et - init) / intlen).floor() as i64;
        rec_idx = rec_idx.clamp(0, n.round() as i64 - 1);
        let rec_offset = seg.data_offset + rec_idx as usize * (rsize as usize) * BYTES_PER_DOUBLE;
        if rec_offset + 2 * BYTES_PER_DOUBLE + 3 * n_coeffs * BYTES_PER_DOUBLE > end_offset {
            return Err("SPK type 2 record is outside the segment".into());
        }
        let mid = read_f64(&self.data, rec_offset, le);
        let radius = read_f64(&self.data, rec_offset + 8, le);
        let x = (et - mid) / radius;
        let xc = read_coeffs(&self.data, rec_offset + 16, n_coeffs, le);
        let yc = read_coeffs(&self.data, rec_offset + 16 + n_coeffs * 8, n_coeffs, le);
        let zc = read_coeffs(&self.data, rec_offset + 16 + 2 * n_coeffs * 8, n_coeffs, le);
        Ok([chebyshev_value(&xc, x), chebyshev_value(&yc, x), chebyshev_value(&zc, x)])
    }

    fn evaluate_type3(&self, seg: &Segment, et: f64) -> Result<[f64; 3], String> {
        let end_offset = seg.data_offset + seg.data_size * BYTES_PER_DOUBLE;
        if end_offset < seg.data_offset + 32 || end_offset > self.data.len() {
            return Err("SPK type 3 segment is outside the file".into());
        }
        let le = self.little_endian;
        let n = read_f64(&self.data, end_offset - 8, le);
        let rsize = read_f64(&self.data, end_offset - 16, le);
        let intlen = read_f64(&self.data, end_offset - 24, le);
        let init = read_f64(&self.data, end_offset - 32, le);
        let n_coeffs = ((rsize - 2.0) / 6.0).round() as usize;
        if n_coeffs == 0 || intlen <= 0.0 {
            return Err("SPK type 3 segment has invalid metadata".into());
        }
        let mut rec_idx = ((et - init) / intlen).floor() as i64;
        rec_idx = rec_idx.clamp(0, n.round() as i64 - 1);
        let rec_offset = seg.data_offset + rec_idx as usize * (rsize as usize) * BYTES_PER_DOUBLE;
        if rec_offset + 2 * BYTES_PER_DOUBLE + 6 * n_coeffs * BYTES_PER_DOUBLE > end_offset {
            return Err("SPK type 3 record is outside the segment".into());
        }
        let mid = read_f64(&self.data, rec_offset, le);
        let radius = read_f64(&self.data, rec_offset + 8, le);
        let x = (et - mid) / radius;
        let xc = read_coeffs(&self.data, rec_offset + 16, n_coeffs, le);
        let yc = read_coeffs(&self.data, rec_offset + 16 + n_coeffs * 8, n_coeffs, le);
        let zc = read_coeffs(&self.data, rec_offset + 16 + 2 * n_coeffs * 8, n_coeffs, le);
        Ok([chebyshev_value(&xc, x), chebyshev_value(&yc, x), chebyshev_value(&zc, x)])
    }

    /// Position in km of `target` relative to `center` at ephemeris time `et`.
    pub fn state(&self, target: i32, center: i32, et: f64) -> Result<[f64; 3], String> {
        if let Some(seg) = self.find_segment(target, center, et) {
            return self.evaluate_segment(seg, et);
        }
        if target == NAIF_MOON && center == NAIF_EARTH {
            let s1 = self.find_segment(NAIF_MOON, NAIF_EMB, et).ok_or("No Moon/EMB segment")?;
            let s2 = self.find_segment(NAIF_EARTH, NAIF_EMB, et).ok_or("No Earth/EMB segment")?;
            let a = self.evaluate_segment(s1, et)?;
            let b = self.evaluate_segment(s2, et)?;
            return Ok(sub(a, b));
        }
        if target == NAIF_EARTH && center == NAIF_MOON {
            let a = self.state(NAIF_EARTH, NAIF_EMB, et)?;
            let b = self.state(NAIF_MOON, NAIF_EMB, et)?;
            return Ok(sub(a, b));
        }
        if target == NAIF_SUN && center == NAIF_EARTH {
            let sun_ssb = self.state_direct_or_ssb(NAIF_SUN, et)?;
            let earth_ssb = self.earth_ssb(et)?;
            return Ok(sub(sun_ssb, earth_ssb));
        }
        if center == NAIF_EARTH {
            let target_ssb = self.state_direct_or_ssb(target, et)?;
            let earth_ssb = self.earth_ssb(et)?;
            return Ok(sub(target_ssb, earth_ssb));
        }
        if target == NAIF_EARTH {
            let earth_ssb = self.earth_ssb(et)?;
            let center_ssb = self.state_direct_or_ssb(center, et)?;
            return Ok(sub(earth_ssb, center_ssb));
        }
        let a = self.state_direct_or_ssb(target, et)?;
        let b = self.state_direct_or_ssb(center, et)?;
        Ok(sub(a, b))
    }

    fn earth_ssb(&self, et: f64) -> Result<[f64; 3], String> {
        let emb = self.state_direct_or_ssb(NAIF_EMB, et)?;
        let earth = self.state(NAIF_EARTH, NAIF_EMB, et)?;
        Ok(add(emb, earth))
    }

    fn state_direct_or_ssb(&self, target: i32, et: f64) -> Result<[f64; 3], String> {
        if let Some(seg) = self.find_segment(target, NAIF_SSB, et) {
            return self.evaluate_segment(seg, et);
        }
        if target == NAIF_EARTH {
            return self.earth_ssb(et);
        }
        Err(format!("No SPK path for target {target} at et {et}"))
    }

    fn body_geocentric(&self, target: i32, et: f64) -> Result<[f64; 3], String> {
        match target {
            NAIF_SUN => self.state(NAIF_SUN, NAIF_EARTH, et),
            NAIF_MOON => self.state(NAIF_MOON, NAIF_EARTH, et),
            NAIF_MERCURY | NAIF_VENUS | NAIF_MARS | NAIF_JUPITER | NAIF_SATURN => self.state(target, NAIF_EARTH, et),
            _ => Err(format!("Unsupported sky body {target}")),
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

fn read_i32(data: &[u8], offset: usize, le: bool) -> i32 {
    if offset + 4 > data.len() {
        return 0;
    }
    let bytes = [data[offset], data[offset + 1], data[offset + 2], data[offset + 3]];
    if le { i32::from_le_bytes(bytes) } else { i32::from_be_bytes(bytes) }
}

fn read_f64(data: &[u8], offset: usize, le: bool) -> f64 {
    if offset + 8 > data.len() {
        return 0.0;
    }
    let bytes = [
        data[offset], data[offset + 1], data[offset + 2], data[offset + 3],
        data[offset + 4], data[offset + 5], data[offset + 6], data[offset + 7],
    ];
    if le { f64::from_le_bytes(bytes) } else { f64::from_be_bytes(bytes) }
}

fn read_coeffs(data: &[u8], offset: usize, count: usize, le: bool) -> Vec<f64> {
    (0..count).map(|k| read_f64(data, offset + k * 8, le)).collect()
}

/// Clenshaw evaluation of a Chebyshev position series at x.
fn chebyshev_value(coeffs: &[f64], x: f64) -> f64 {
    let n = coeffs.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 {
        return coeffs[0];
    }
    let x2 = 2.0 * x;
    let mut b2 = 0.0;
    let mut b1 = 0.0;
    for k in (1..n).rev() {
        let b0 = coeffs[k] + x2 * b1 - b2;
        b2 = b1;
        b1 = b0;
    }
    coeffs[0] + x * b1 - b2
}

// ---------------------------------------------------------------------------
// Time scales
// ---------------------------------------------------------------------------

const LEAP_SECONDS: [(f64, f64); 28] = [
    (2441317.5, 10.0), (2441499.5, 11.0), (2441683.5, 12.0), (2442048.5, 13.0),
    (2442413.5, 14.0), (2442778.5, 15.0), (2443144.5, 16.0), (2443509.5, 17.0),
    (2443874.5, 18.0), (2444239.5, 19.0), (2444786.5, 20.0), (2445151.5, 21.0),
    (2445516.5, 22.0), (2446247.5, 23.0), (2447161.5, 24.0), (2447892.5, 25.0),
    (2448257.5, 26.0), (2448804.5, 27.0), (2449169.5, 28.0), (2449534.5, 29.0),
    (2450083.5, 30.0), (2450630.5, 31.0), (2451179.5, 32.0), (2453736.5, 33.0),
    (2454832.5, 34.0), (2456109.5, 35.0), (2457204.5, 36.0), (2457754.5, 37.0),
];

pub fn delta_at(jd_utc: f64) -> f64 {
    let mut value = 10.0;
    for (jd, dat) in LEAP_SECONDS {
        if jd_utc >= jd {
            value = dat;
        } else {
            break;
        }
    }
    value
}

pub fn tdb_minus_tt(jd_tt: f64) -> f64 {
    let d = jd_tt - J2000;
    let g = (357.53 + 0.985_600_3 * d) * RAD;
    0.001_658 * g.sin() + 0.000_014 * (2.0 * g).sin()
}

/// Convert a UTC instant (Unix milliseconds) to SPK ephemeris time (TDB seconds past J2000).
pub fn utc_ms_to_et(utc_ms: i64) -> f64 {
    let jd_utc = utc_ms as f64 / 86_400_000.0 + 2_440_587.5;
    let jd_tt = jd_utc + (delta_at(jd_utc) + 32.184) / 86_400.0;
    (jd_tt - J2000) * 86_400.0 + tdb_minus_tt(jd_tt)
}

fn delta_t_polynomial(jd_tt: f64) -> f64 {
    let y = 2000.0 + (jd_tt - J2000) / 365.25;
    if y < -500.0 {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    } else if y < 500.0 {
        let u = y / 100.0;
        10583.6 - 1014.41 * u + 33.78311 * u * u - 5.952053 * u.powi(3) - 0.1798452 * u.powi(4) + 0.022174192 * u.powi(5) + 0.0090316521 * u.powi(6)
    } else if y < 1600.0 {
        let u = (y - 1000.0) / 100.0;
        1574.2 - 556.01 * u + 71.23472 * u * u + 0.319781 * u.powi(3) - 0.8503463 * u.powi(4) - 0.005050998 * u.powi(5) + 0.0083572073 * u.powi(6)
    } else if y < 1700.0 {
        let t = y - 1600.0;
        120.0 - 0.9808 * t - 0.01532 * t * t + t.powi(3) / 7129.0
    } else if y < 1800.0 {
        let t = y - 1700.0;
        8.83 + 0.1603 * t - 0.0059285 * t * t + 0.00013336 * t.powi(3) - t.powi(4) / 1_174_000.0
    } else if y < 1860.0 {
        let t = y - 1800.0;
        13.72 - 0.332447 * t + 0.0068612 * t * t + 0.0041116 * t.powi(3) - 0.00037436 * t.powi(4) + 0.0000121272 * t.powi(5) - 0.0000001699 * t.powi(6) + 0.000000000875 * t.powi(7)
    } else if y < 1900.0 {
        let t = y - 1860.0;
        7.62 + 0.5737 * t - 0.251754 * t * t + 0.01680668 * t.powi(3) - 0.0004473624 * t.powi(4) + t.powi(5) / 233_174.0
    } else if y < 1920.0 {
        let t = y - 1900.0;
        -2.79 + 1.494119 * t - 0.0598939 * t * t + 0.0061966 * t.powi(3) - 0.000197 * t.powi(4)
    } else if y < 1941.0 {
        let t = y - 1920.0;
        21.2 + 0.84493 * t - 0.0761 * t * t + 0.0020936 * t.powi(3)
    } else if y < 1961.0 {
        let t = y - 1950.0;
        29.07 + 0.407 * t - t * t / 233.0 + t.powi(3) / 2547.0
    } else if y < 1986.0 {
        let t = y - 1975.0;
        45.45 + 1.067 * t - t * t / 260.0 - t.powi(3) / 718.0
    } else if y < 2005.0 {
        let t = y - 2000.0;
        63.86 + 0.3345 * t - 0.060374 * t * t + 0.0017275 * t.powi(3) + 0.000651814 * t.powi(4) + 0.00002373599 * t.powi(5)
    } else if y < 2050.0 {
        let t = y - 2000.0;
        62.92 + 0.32217 * t + 0.005589 * t * t
    } else if y < 2150.0 {
        -20.0 + 32.0 * ((y - 1820.0) / 100.0).powi(2) - 0.5628 * (2150.0 - y)
    } else {
        let u = (y - 1820.0) / 100.0;
        -20.0 + 32.0 * u * u
    }
}

/// Full time scales used by the IERS Earth-orientation transform: (jdTT, jdUT1).
fn time_scales(utc_ms: i64) -> (f64, f64) {
    let jd_utc = utc_ms as f64 / 86_400_000.0 + 2_440_587.5;
    let jd_tt = jd_utc + (delta_at(jd_utc) + 32.184) / 86_400.0;
    let delta_t = delta_t_polynomial(jd_tt);
    let jd_ut1 = jd_tt - delta_t / 86_400.0;
    (jd_tt, jd_ut1)
}

type M3 = [f64; 9];

fn mvmul(m: M3, v: [f64; 3]) -> [f64; 3] {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

fn mmmul(a: M3, b: M3) -> M3 {
    [
        a[0] * b[0] + a[1] * b[3] + a[2] * b[6],
        a[0] * b[1] + a[1] * b[4] + a[2] * b[7],
        a[0] * b[2] + a[1] * b[5] + a[2] * b[8],
        a[3] * b[0] + a[4] * b[3] + a[5] * b[6],
        a[3] * b[1] + a[4] * b[4] + a[5] * b[7],
        a[3] * b[2] + a[4] * b[5] + a[5] * b[8],
        a[6] * b[0] + a[7] * b[3] + a[8] * b[6],
        a[6] * b[1] + a[7] * b[4] + a[8] * b[7],
        a[6] * b[2] + a[7] * b[5] + a[8] * b[8],
    ]
}

fn mtranspose(m: M3) -> M3 {
    [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]
}

fn rot_y(theta: f64) -> M3 {
    let (s, c) = theta.sin_cos();
    [c, 0.0, -s, 0.0, 1.0, 0.0, s, 0.0, c]
}

fn rot_z(theta: f64) -> M3 {
    let (s, c) = theta.sin_cos();
    [c, s, 0.0, -s, c, 0.0, 0.0, 0.0, 1.0]
}

fn arcsec_to_rad(arcsec: f64) -> f64 {
    let r = (arcsec * RAD / 3600.0) % (2.0 * std::f64::consts::PI);
    if r >= 0.0 { r } else { r + 2.0 * std::f64::consts::PI }
}

fn compute_cip(jd_tt: f64) -> (f64, f64, f64) {
    let t = (jd_tt - J2000) / 36_525.0;
    let l = arcsec_to_rad(485_868.249_036 + t * (1_717_915_923.217_8 + t * (31.8792 + t * (0.051_635 + t * -0.000_244_7))));
    let lp = arcsec_to_rad(1_287_104.793_048 + t * (1_295_965.810_481 + t * (-0.5532 + t * (0.000_136 + t * -0.000_011_49))));
    let f = arcsec_to_rad(335_779.526_232 + t * (1_739_527.262_847_8 + t * (-12.7512 + t * (-0.001_037 + t * 0.000_004_17))));
    let d = arcsec_to_rad(1_072_260.703_692 + t * (1_602_961.601_209 + t * (-6.3706 + t * (0.006_593 + t * -0.000_031_69))));
    let om = arcsec_to_rad(450_160.398_036 + t * (-69_628.905_431 + t * (7.4722 + t * (0.007_702 + t * -0.000_059_39))));
    let mut dpsi = 0.0;
    let mut deps = 0.0;
    for row in NUT_2000B {
        let arg = row[0] as f64 * l + row[1] as f64 * lp + row[2] as f64 * f + row[3] as f64 * d + row[4] as f64 * om;
        let (sin_a, cos_a) = arg.sin_cos();
        dpsi += (row[5] as f64 + row[6] as f64 * t) * sin_a + row[7] as f64 * cos_a;
        deps += (row[8] as f64 + row[9] as f64 * t) * cos_a + row[10] as f64 * sin_a;
    }
    let uas = 1e-7;
    let dpsi_rad = dpsi * uas * RAD / 3600.0;
    let deps_rad = deps * uas * RAD / 3600.0;
    let eps0 = (84_381.406 + t * (-46.836_769 + t * (-0.000_183_1 + t * (0.000_002_003_4 + t * (-0.000_000_000_576 + t * -0.000_000_000_043_4))))) * RAD / 3600.0;
    let x_arcsec = -0.016_617 + t * (2_004.191_898 + t * (-0.429_782_9 + t * (-0.198_618_34 + t * (0.000_007_578 + t * 0.000_000_059_285))));
    let y_arcsec = -0.000_006_951 + t * (-0.025_896 + t * (-22.407_274_7 + t * (0.000_190_059 + t * (0.000_001_112_526 + t * 0.000_000_000_013_58))));
    let x = x_arcsec * RAD / 3600.0 + dpsi_rad * eps0.sin();
    let y = y_arcsec * RAD / 3600.0 - deps_rad;
    let s_poly = -0.041_775 * t * RAD / 3600.0;
    let s = -x * y / 2.0 + s_poly;
    (x, y, s)
}

fn compute_era(jd_ut1: f64) -> f64 {
    let du = jd_ut1 - J2000;
    let era = 2.0 * std::f64::consts::PI * (0.779_057_273_264 + 1.002_737_811_911_354_6 * du);
    era.rem_euclid(2.0 * std::f64::consts::PI)
}

fn celestial_motion_matrix(x: f64, y: f64, s: f64) -> M3 {
    let r2 = x * x + y * y;
    let e = if r2 > 0.0 { y.atan2(x) } else { 0.0 };
    let d = r2.sqrt().asin();
    mmmul(rot_z(-(e + s)), mmmul(rot_y(d), rot_z(e)))
}

fn gcrs_to_itrs_iers(v: [f64; 3], utc_ms: i64) -> [f64; 3] {
    let (jd_tt, jd_ut1) = time_scales(utc_ms);
    let (x, y, s) = compute_cip(jd_tt);
    let q = celestial_motion_matrix(x, y, s);
    let r = rot_z(compute_era(jd_ut1));
    mvmul(mmmul(r, q), v)
}

fn itrs_to_gcrs_iers(v: [f64; 3], utc_ms: i64) -> [f64; 3] {
    let (jd_tt, jd_ut1) = time_scales(utc_ms);
    let (x, y, s) = compute_cip(jd_tt);
    let q = celestial_motion_matrix(x, y, s);
    let r = rot_z(compute_era(jd_ut1));
    mvmul(mmmul(mtranspose(q), mtranspose(r)), v)
}

/// Convert ephemeris time back to UTC Unix milliseconds.
pub fn et_to_utc_ms(et: f64) -> i64 {
    let jd_tt = J2000 + et / 86_400.0;
    let jd_utc_est = jd_tt - 70.0 / 86_400.0;
    let jd_utc = jd_tt - (delta_at(jd_utc_est) + 32.184) / 86_400.0;
    ((jd_utc - 2_440_587.5) * 86_400_000.0).round() as i64
}

/// Geodetic latitude/longitude/elevation (km) to Earth-fixed km.
pub fn geodetic_ecef_km(latitude: f64, longitude: f64, elevation_km: f64) -> [f64; 3] {
    let phi = latitude * RAD;
    let lam = longitude * RAD;
    let sin_phi = phi.sin();
    let cos_phi = phi.cos();
    let n = EARTH_RADIUS_KM / (1.0 - WGS84_E2 * sin_phi * sin_phi).sqrt();
    [
        (n + elevation_km) * cos_phi * lam.cos(),
        (n + elevation_km) * cos_phi * lam.sin(),
        (n * (1.0 - WGS84_E2) + elevation_km) * sin_phi,
    ]
}

/// Topocentric airless altitude and azimuth (degrees) of a geocentric GCRS vector in km.
pub fn topocentric_az_alt(body_gcrs_km: [f64; 3], latitude: f64, longitude: f64, utc_ms: i64) -> (f64, f64) {
    let body_itrs = gcrs_to_itrs_iers(body_gcrs_km, utc_ms);
    let obs_itrs = geodetic_ecef_km(latitude, longitude, 0.0);
    let d = sub(body_itrs, obs_itrs);
    let phi = latitude * RAD;
    let lam = longitude * RAD;
    let sin_phi = phi.sin();
    let cos_phi = phi.cos();
    let sin_lam = lam.sin();
    let cos_lam = lam.cos();
    let e = -sin_lam * d[0] + cos_lam * d[1];
    let n = -sin_phi * cos_lam * d[0] - sin_phi * sin_lam * d[1] + cos_phi * d[2];
    let u = cos_phi * cos_lam * d[0] + cos_phi * sin_lam * d[1] + sin_phi * d[2];
    let horizontal = (e * e + n * n).sqrt();
    let altitude = u.atan2(horizontal) * DEG;
    let mut azimuth = e.atan2(n) * DEG;
    if azimuth < 0.0 {
        azimuth += 360.0;
    }
    (altitude, azimuth)
}

/// Earth-fixed observer position rotated into GCRS (for topocentric vectors).
fn observer_gcrs_km(utc_ms: i64, latitude: f64, longitude: f64) -> [f64; 3] {
    itrs_to_gcrs_iers(geodetic_ecef_km(latitude, longitude, 0.0), utc_ms)
}

// ---------------------------------------------------------------------------
// Public sky snapshot
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MoonPhase {
    pub illumination: f64,
    pub waxing: bool,
    pub elongation: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkyBody {
    pub key: String,
    pub name: String,
    pub altitude: f64,
    pub azimuth: f64,
    pub declination: f64,
    pub hour_angle: f64,
    pub right_ascension: f64,
    pub distance_km: f64,
    pub distance_au: f64,
    pub angular_diameter_deg: f64,
    pub illumination: Option<f64>,
    pub phase_angle_deg: Option<f64>,
    pub up: bool,
    pub precision: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkySnapshot {
    pub utc_ms: i64,
    pub lst: f64,
    pub sun: SkyBody,
    pub moon: SkyBody,
    pub planets: Vec<SkyBody>,
    pub phase: MoonPhase,
    pub moon_age_days: f64,
    pub angular_sun_deg: f64,
    pub angular_moon_deg: f64,
    pub precision: String,
}

impl Ephemeris {
    fn geocentric_vector(&self, target: i32, et: f64) -> Result<[f64; 3], String> {
        self.body_geocentric(target, et)
    }

    fn make_body(&self, key: &str, name: &str, target: i32, utc_ms: i64, lat: f64, lon: f64, et: f64) -> Result<SkyBody, String> {
        let g = self.geocentric_vector(target, et)?;
        let (altitude, azimuth) = topocentric_az_alt(g, lat, lon, utc_ms);
        let (declination, hour_angle) = equatorial_from_altaz(altitude, azimuth, lat);
        let lst = local_sidereal_degrees(utc_ms, lon);
        let right_ascension = norm360(lst - hour_angle);
        let obs = observer_gcrs_km(utc_ms, lat, lon);
        let topo = sub(g, obs);
        let distance_km = norm(topo);
        let radius = match target {
            NAIF_SUN => SUN_RADIUS_KM,
            NAIF_MOON => MOON_RADIUS_KM,
            NAIF_MERCURY => 2_439.7,
            NAIF_VENUS => 6_051.8,
            NAIF_MARS => 3_389.5,
            NAIF_JUPITER => 69_911.0,
            NAIF_SATURN => 58_232.0,
            _ => 1.0,
        };
        let angular_diameter_deg = angular_diameter_deg(radius, distance_km);
        let mut illumination = None;
        let mut phase_angle_deg = None;
        if target != NAIF_SUN {
            let sun_g = self.geocentric_vector(NAIF_SUN, et)?;
            let (illum, phase) = phase_illumination(sub(sun_g, g), [-g[0], -g[1], -g[2]]);
            illumination = Some(illum);
            phase_angle_deg = Some(phase);
        }
        Ok(SkyBody {
            key: key.to_string(),
            name: name.to_string(),
            altitude,
            azimuth,
            declination,
            hour_angle,
            right_ascension,
            distance_km,
            distance_au: distance_km / crate::astronomy::AU_KM,
            angular_diameter_deg,
            illumination,
            phase_angle_deg,
            up: altitude > HORIZON_DEG,
            precision: "DE442S".into(),
        })
    }

    pub fn moon_phase(&self, utc_ms: i64) -> Result<MoonPhase, String> {
        let et = utc_ms_to_et(utc_ms);
        let moon = self.geocentric_vector(NAIF_MOON, et)?;
        let sun = self.geocentric_vector(NAIF_SUN, et)?;
        let rm = norm(moon);
        let rs = norm(sun);
        let cos_elong = clamp((moon[0] * sun[0] + moon[1] * sun[1] + moon[2] * sun[2]) / (rm * rs), -1.0, 1.0);
        let elongation_deg = cos_elong.acos() * DEG;
        let moon_to_sun = sub(sun, moon);
        let moon_to_earth = [-moon[0], -moon[1], -moon[2]];
        let (illumination, _phase_angle) = phase_illumination(moon_to_sun, moon_to_earth);
        let cross_z = sun[0] * moon[1] - sun[1] * moon[0];
        let waxing = cross_z > 0.0;
        Ok(MoonPhase {
            illumination: clamp(illumination, 0.0, 1.0),
            waxing,
            elongation: if waxing { elongation_deg } else { 360.0 - elongation_deg },
        })
    }

    /// Geocentric lunar age in mean solar days since the last conjunction.
    pub fn moon_age_days(&self, utc_ms: i64) -> Result<f64, String> {
        let jd_utc = utc_ms as f64 / 86_400_000.0 + 2_440_587.5;
        let jd_tt = jd_utc + (delta_at(jd_utc) + 32.184) / 86_400.0;
        let elongation = |jd: f64| -> Result<f64, String> {
            let et = (jd - J2000) * 86_400.0 + tdb_minus_tt(jd);
            let moon = self.geocentric_vector(NAIF_MOON, et)?;
            let sun = self.geocentric_vector(NAIF_SUN, et)?;
            let rm = norm(moon);
            let rs = norm(sun);
            let cos_elong = clamp((moon[0] * sun[0] + moon[1] * sun[1] + moon[2] * sun[2]) / (rm * rs), -1.0, 1.0);
            let elong = cos_elong.acos() * DEG;
            let cross_z = sun[0] * moon[1] - sun[1] * moon[0];
            Ok(if cross_z > 0.0 { elong } else { 360.0 - elong })
        };
        let step = 0.25;
        let mut right = jd_tt;
        let mut b = elongation(right)?;
        for _ in 0..128 {
            let left = right - step;
            let a = elongation(left)?;
            if a > 300.0 && b < 60.0 {
                let mut lo = left;
                let mut hi = right;
                for _ in 0..28 {
                    let mid = (lo + hi) / 2.0;
                    if elongation(mid)? > 180.0 { lo = mid; } else { hi = mid; }
                }
                let conjunction = (lo + hi) / 2.0;
                return Ok((jd_tt - conjunction).max(0.0));
            }
            right = left;
            b = a;
        }
        Err("No recent lunar conjunction found".into())
    }

    /// Full-deck snapshot: Sun, Moon, phase, lunar age and the five naked-eye planets.
    pub fn sky_snapshot(&self, utc_ms: i64, lat: f64, lon: f64) -> Result<SkySnapshot, String> {
        if !self.in_span(utc_ms) {
            return Err("Date is outside the DE442S kernel span (1849-2150)".into());
        }
        let et = utc_ms_to_et(utc_ms);
        let sun = self.make_body("sun", "Sun", NAIF_SUN, utc_ms, lat, lon, et)?;
        let moon = self.make_body("moon", "Moon", NAIF_MOON, utc_ms, lat, lon, et)?;
        let phase = self.moon_phase(utc_ms)?;
        let age = self.moon_age_days(utc_ms).unwrap_or(0.0);
        let mut planets = Vec::with_capacity(5);
        for (key, name, target) in [
            ("mercury", "Mercury", NAIF_MERCURY),
            ("venus", "Venus", NAIF_VENUS),
            ("mars", "Mars", NAIF_MARS),
            ("jupiter", "Jupiter", NAIF_JUPITER),
            ("saturn", "Saturn", NAIF_SATURN),
        ] {
            if let Ok(body) = self.make_body(key, name, target, utc_ms, lat, lon, et) {
                planets.push(body);
            }
        }
        let angular_sun_deg = sun.angular_diameter_deg;
        let angular_moon_deg = moon.angular_diameter_deg;
        Ok(SkySnapshot {
            utc_ms,
            lst: local_sidereal_degrees(utc_ms, lon),
            sun,
            moon,
            planets,
            phase,
            moon_age_days: age,
            angular_sun_deg,
            angular_moon_deg,
            precision: "DE442S · JPL".into(),
        })
    }

    /// Topocentric altitude of a body at ephemeris time (for rise/set and crescent tests).
    fn altitude_at_et(&self, target: i32, et: f64, lat: f64, lon: f64) -> Result<f64, String> {
        let utc_ms = et_to_utc_ms(et);
        let g = self.body_geocentric(target, et)?;
        Ok(topocentric_az_alt(g, lat, lon, utc_ms).0)
    }

    /// Find a horizon crossing (default -0.833°) between two UTC instants.
    pub fn find_crossing(
        &self,
        target: i32,
        start_ms: i64,
        end_ms: i64,
        lat: f64,
        lon: f64,
        threshold_deg: f64,
        rising: bool,
    ) -> Option<i64> {
        let step: i64 = 10 * MINUTE_MS;
        let mut prev_ms = start_ms;
        let mut prev_f = self.altitude_at_et(target, utc_ms_to_et(prev_ms), lat, lon).ok()? - threshold_deg;
        let mut t = start_ms + step;
        while t <= end_ms + step {
            let curr_ms = t.min(end_ms);
            let curr_f = match self.altitude_at_et(target, utc_ms_to_et(curr_ms), lat, lon) {
                Ok(v) => v - threshold_deg,
                Err(_) => return None,
            };
            let crosses = if rising { prev_f < 0.0 && curr_f >= 0.0 } else { prev_f >= 0.0 && curr_f < 0.0 };
            if crosses {
                let mut lo_ms = prev_ms;
                let mut hi_ms = curr_ms;
                let mut lo_f = prev_f;
                for _ in 0..22 {
                    let mid = (lo_ms + hi_ms) / 2;
                    let mid_f = self.altitude_at_et(target, utc_ms_to_et(mid), lat, lon).ok()? - threshold_deg;
                    if (mid_f < 0.0) == (lo_f < 0.0) {
                        lo_ms = mid;
                        lo_f = mid_f;
                    } else {
                        hi_ms = mid;
                    }
                }
                return Some((lo_ms + hi_ms) / 2);
            }
            prev_ms = curr_ms;
            prev_f = curr_f;
            if curr_ms >= end_ms {
                break;
            }
            t += step;
        }
        None
    }

    /// Sunrise and sunset in the 24 hours starting at `day_start_ms`.
    pub fn sun_rise_set(&self, day_start_ms: i64, lat: f64, lon: f64) -> (Option<i64>, Option<i64>) {
        let rise = self.find_crossing(NAIF_SUN, day_start_ms, day_start_ms + DAY_MS, lat, lon, HORIZON_DEG, true);
        let set = self.find_crossing(NAIF_SUN, day_start_ms, day_start_ms + DAY_MS, lat, lon, HORIZON_DEG, false);
        (rise, set)
    }

    /// Next rise and set of the Sun or Moon from `now_ms`, searching 30 hours ahead.
    pub fn next_rise_set(&self, target: i32, now_ms: i64, lat: f64, lon: f64) -> (Option<i64>, Option<i64>) {
        let end = now_ms + 30 * 3_600_000;
        let rise = self.find_crossing(target, now_ms, end, lat, lon, HORIZON_DEG, true);
        let set = match rise {
            Some(r) => self.find_crossing(target, r, end, lat, lon, HORIZON_DEG, false),
            None => self.find_crossing(target, now_ms, end, lat, lon, HORIZON_DEG, false),
        };
        (rise, set)
    }

    // -----------------------------------------------------------------------
    // Crescent visibility (Odeh 2006), used for the predicted Hijri date
    // -----------------------------------------------------------------------

    pub fn geocentric_sun_moon(&self, utc_ms: i64) -> Result<([f64; 3], [f64; 3]), String> {
        let et = utc_ms_to_et(utc_ms);
        Ok((self.geocentric_vector(NAIF_MOON, et)?, self.geocentric_vector(NAIF_SUN, et)?))
    }

    pub fn sun_altitude(&self, utc_ms: i64, lat: f64, lon: f64) -> f64 {
        self.altitude_at_et(NAIF_SUN, utc_ms_to_et(utc_ms), lat, lon).unwrap_or(-90.0)
    }

    pub fn body_alt_az(&self, target: i32, utc_ms: i64, lat: f64, lon: f64) -> Result<(f64, f64), String> {
        let et = utc_ms_to_et(utc_ms);
        let g = self.body_geocentric(target, et)?;
        Ok(topocentric_az_alt(g, lat, lon, utc_ms))
    }

    pub fn topocentric_vectors(&self, utc_ms: i64, lat: f64, lon: f64) -> Result<([f64; 3], [f64; 3], [f64; 3], [f64; 3]), String> {
        let et = utc_ms_to_et(utc_ms);
        let moon = self.geocentric_vector(NAIF_MOON, et)?;
        let sun = self.geocentric_vector(NAIF_SUN, et)?;
        let obs = observer_gcrs_km(utc_ms, lat, lon);
        Ok((moon, sun, sub(moon, obs), sub(sun, obs)))
    }

    pub fn ecliptic_latitude(&self, target: i32, utc_ms: i64) -> Result<f64, String> {
        let et = utc_ms_to_et(utc_ms);
        let g = self.body_geocentric(target, et)?;
        Ok(ecliptic_latitude_from_vector(g, utc_ms))
    }
}

/// Odeh criterion V value and zone from ARCV and crescent width W (arcminutes).
pub fn odeh_v(arcv: f64, w: f64) -> f64 {
    let w_min = 11.8371 - 6.3226 * w + 0.7319 * w * w - 0.1018 * w * w * w;
    arcv - w_min
}

pub fn odeh_zone(v: f64) -> &'static str {
    if v >= 5.65 { "A" } else if v >= 2.0 { "B" } else if v >= -0.96 { "C" } else { "D" }
}

pub fn crescent_width_arcmin(moon_topo_km: [f64; 3], arc_l_deg: f64) -> f64 {
    let r_moon = norm(moon_topo_km);
    if r_moon <= 0.0 {
        return 0.0;
    }
    let sd_moon_arcmin = (MOON_RADIUS_KM / r_moon).atan() * DEG * 60.0;
    sd_moon_arcmin * (1.0 - (arc_l_deg * RAD).cos())
}

/// Find the new moon (Sun-Moon elongation wrap) nearest to `jd_tt`.
pub fn nearest_new_moon_jd(ephem: &Ephemeris, jd_tt: f64) -> Result<f64, String> {
    let elongation = |jd: f64| -> Result<f64, String> {
        let et = (jd - J2000) * 86_400.0 + tdb_minus_tt(jd);
        let moon = ephem.geocentric_vector(NAIF_MOON, et)?;
        let sun = ephem.geocentric_vector(NAIF_SUN, et)?;
        let rm = norm(moon);
        let rs = norm(sun);
        let cos_elong = clamp((moon[0] * sun[0] + moon[1] * sun[1] + moon[2] * sun[2]) / (rm * rs), -1.0, 1.0);
        let elong = cos_elong.acos() * DEG;
        let cross_z = sun[0] * moon[1] - sun[1] * moon[0];
        Ok(if cross_z > 0.0 { elong } else { 360.0 - elong })
    };
    let step = 0.25;
    let start = jd_tt - 16.0;
    let mut left = start;
    let mut a = elongation(left)?;
    let mut best: Option<f64> = None;
    for _ in 0..128 {
        let right = left + step;
        let b = elongation(right)?;
        if a > 300.0 && b < 60.0 {
            let mut lo = left;
            let mut hi = right;
            for _ in 0..28 {
                let mid = (lo + hi) / 2.0;
                if elongation(mid)? > 180.0 { lo = mid; } else { hi = mid; }
            }
            let conj = (lo + hi) / 2.0;
            if best.map(|prev| (conj - jd_tt).abs() < (prev - jd_tt).abs()).unwrap_or(true) {
                best = Some(conj);
            }
        }
        left = right;
        a = b;
        if right > jd_tt + 16.0 {
            break;
        }
    }
    best.ok_or_else(|| "No new moon found near the requested date".into())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EclipseEstimate {
    pub kind: String,
    pub utc_ms: i64,
    pub separation_deg: f64,
    pub precision: String,
}

/// Scan ahead for the next solar or lunar eclipse from the DE442S positions.
/// Solar: geocentric Sun-Moon separation under 1.58°. Lunar: Moon under 1.5° from
/// the anti-solar point. This is an estimate of the next eclipse date, not a
/// local visibility map.
pub fn next_eclipse(ephem: &Ephemeris, from_ms: i64, search_days: i64) -> Option<EclipseEstimate> {
    let step = 6 * 3_600_000i64; // 6 hours
    let end = from_ms + search_days * DAY_MS;
    let mut best: Option<EclipseEstimate> = None;
    let mut t = from_ms;
    let sep_at = |ms: i64| -> Option<(f64, f64)> {
        let et = utc_ms_to_et(ms);
        let moon = ephem.geocentric_vector(NAIF_MOON, et).ok()?;
        let sun = ephem.geocentric_vector(NAIF_SUN, et).ok()?;
        let solar = angular_separation_deg(moon, sun);
        let anti = [-sun[0], -sun[1], -sun[2]];
        let lunar = angular_separation_deg(moon, anti);
        Some((solar, lunar))
    };
    let _ = sep_at(t)?;
    while t + step <= end {
        let next_t = t + step;
        let (solar, lunar) = sep_at(next_t)?;
        // Solar minimum around new moon.
        if solar < 1.6 {
            if let Some((min_t, min_sep)) = refine_minimum(&sep_at, (t - step).max(from_ms), next_t + step, true) {
                if min_t >= from_ms && min_sep < 1.6 && (best.as_ref().map(|b| min_t < b.utc_ms).unwrap_or(true) || best.as_ref().map(|b| b.kind != "solar").unwrap_or(false)) {
                    let candidate = EclipseEstimate { kind: "solar".into(), utc_ms: min_t, separation_deg: min_sep, precision: "DE442S estimate".into() };
                    if best.as_ref().map(|b| candidate.utc_ms < b.utc_ms).unwrap_or(true) {
                        best = Some(candidate);
                    }
                }
            }
        }
        // Lunar minimum around full moon.
        if lunar < 1.55 {
            if let Some((min_t, min_sep)) = refine_minimum(&sep_at, (t - step).max(from_ms), next_t + step, false) {
                let candidate = EclipseEstimate { kind: "lunar".into(), utc_ms: min_t, separation_deg: min_sep, precision: "DE442S estimate".into() };
                if min_t >= from_ms && min_sep < 1.55 && best.as_ref().map(|b| candidate.utc_ms < b.utc_ms).unwrap_or(true) {
                    best = Some(candidate);
                }
            }
        }
        t = next_t;
        if let Some(ref found) = best {
            if found.utc_ms < t - 2 * DAY_MS {
                break;
            }
        }
    }
    best
}

fn refine_minimum(sep_at: &dyn Fn(i64) -> Option<(f64, f64)>, lo: i64, hi: i64, solar: bool) -> Option<(i64, f64)> {
    let mut a = lo;
    let mut b = hi;
    let value = |ms: i64| -> Option<f64> { sep_at(ms).map(|(s, l)| if solar { s } else { l }) };
    for _ in 0..28 {
        let m1 = a + (b - a) / 3;
        let m2 = b - (b - a) / 3;
        let v1 = value(m1)?;
        let v2 = value(m2)?;
        if v1 < v2 { b = m2; } else { a = m1; }
    }
    let mid = (a + b) / 2;
    Some((mid, value(mid)?))
}
