//! Local location parsing and offline place lookup helpers.

use serde::{Deserialize, Serialize};

/// Parse coordinates from a Google Maps share link or plain "lat, lon" text.
/// Shortened maps.app.goo.gl links cannot be expanded offline and are rejected
/// with a clear message.
pub fn parse_coordinates(input: &str) -> Result<(f64, f64), String> {
    let text = input.trim();
    if text.is_empty() {
        return Err("Enter coordinates or a Google Maps link".into());
    }
    if text.contains("maps.app.goo.gl") || text.contains("goo.gl/maps") {
        return Err("Shortened Google Maps links cannot be expanded offline. Copy the coordinates or open the link and paste the full URL.".into());
    }
    // !3dLAT!4dLON (place pin)
    if let Some(idx) = text.find("!3d") {
        let rest = &text[idx + 3..];
        if let Some(end) = rest.find('!') {
            if let Some((lat, lon)) = parse_pair(&rest[..end], rest.find("!4d").map(|p| &rest[p + 3..])) {
                return validate(lat, lon);
            }
        }
    }
    // @LAT,LON,zoom
    if let Some(idx) = text.find('@') {
        let rest = &text[idx + 1..];
        let end = rest.find(|c: char| c == '/' || c == '?' || c == ' ').unwrap_or(rest.len());
        let mut pair = rest[..end].split(',');
        if let (Some(lat_s), Some(lon_s)) = (pair.next(), pair.next()) {
            if let (Ok(lat), Ok(lon)) = (lat_s.trim().parse::<f64>(), lon_s.trim().parse::<f64>()) {
                return validate(lat, lon);
            }
        }
    }
    // Query forms: q=lat,lon / ll=lat,lon / query=lat,lon
    for marker in ["q=", "ll=", "query="] {
        if let Some(idx) = text.find(marker) {
            let rest = &text[idx + marker.len()..];
            let end = rest.find('&').unwrap_or(rest.len());
            let part = rest[..end].split('(').next().unwrap_or("").trim();
            if let Some((lat_s, lon_s)) = part.split_once(',') {
                if let (Ok(lat), Ok(lon)) = (lat_s.trim().parse::<f64>(), lon_s.trim().parse::<f64>()) {
                    return validate(lat, lon);
                }
            }
        }
    }
    // Plain "lat, lon"
    let cleaned = text.replace(['(', ')', ';'], " ");
    if let Some((lat_s, lon_s)) = cleaned.split_once(',') {
        if let (Ok(lat), Ok(lon)) = (lat_s.trim().parse::<f64>(), lon_s.trim().parse::<f64>()) {
            return validate(lat, lon);
        }
    }
    Err("Could not read coordinates. Paste a Google Maps link that contains @latitude,longitude, or enter latitude and longitude manually.".into())
}

fn parse_pair(lat_part: &str, lon_part: Option<&str>) -> Option<(f64, f64)> {
    let lat = lat_part.trim().parse::<f64>().ok()?;
    let lon_text = lon_part?;
    let end = lon_text.find(|c: char| c == '!' || c == '&' || c == '/' || c == ' ').unwrap_or(lon_text.len());
    let lon = lon_text[..end].trim().parse::<f64>().ok()?;
    Some((lat, lon))
}

fn validate(lat: f64, lon: f64) -> Result<(f64, f64), String> {
    if !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
        return Err("Coordinates are out of range (latitude -90..90, longitude -180..180)".into());
    }
    Ok((lat, lon))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub country: String,
    pub timezone: String,
    pub population: u32,
}

pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0088;
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

/// Parse the two GeoNames TSV parts into places. Lines with fewer than six
/// columns are skipped. Country names are resolved separately.
pub fn parse_towns(parts: &[&str]) -> Vec<Place> {
    let mut places = Vec::new();
    for part in parts {
        for line in part.lines() {
            let mut cols = line.split('\t');
            let name = cols.next().unwrap_or("").trim();
            let lat = cols.next().and_then(|v| v.parse::<f64>().ok());
            let lon = cols.next().and_then(|v| v.parse::<f64>().ok());
            let country = cols.next().unwrap_or("").trim().to_string();
            let timezone = cols.next().unwrap_or("").trim().to_string();
            let population = cols.next().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            if let (false, Some(lat), Some(lon)) = (name.is_empty(), lat, lon) {
                places.push(Place { name: name.to_string(), lat, lon, country, timezone, population });
            }
        }
    }
    places
}

/// Rule from the original app: the most populous place within 10 km; if none,
/// the nearest place within 50 km; otherwise none.
pub fn nearest_place(places: &[Place], lat: f64, lon: f64) -> Option<&Place> {
    let mut best_near: Option<(&Place, f64)> = None;
    let mut best_any: Option<(&Place, f64)> = None;
    for place in places {
        let d = haversine_km(lat, lon, place.lat, place.lon);
        if d <= 50.0 && best_any.map(|(_, bd)| d < bd).unwrap_or(true) {
            best_any = Some((place, d));
        }
        if d <= 10.0 {
            let better = match best_near {
                None => true,
                Some((bp, bd)) => place.population > bp.population || (place.population == bp.population && d < bd),
            };
            if better {
                best_near = Some((place, d));
            }
        }
    }
    best_near.map(|(p, _)| p).or_else(|| best_any.map(|(p, _)| p))
}

/// Case-insensitive place search ordered by population, for the location picker.
pub fn search_places<'a>(places: &'a [Place], query: &str, limit: usize) -> Vec<&'a Place> {
    let q = query.trim().to_lowercase();
    if q.len() < 2 {
        return Vec::new();
    }
    let mut hits: Vec<&Place> = places
        .iter()
        .filter(|p| p.name.to_lowercase().starts_with(&q) || p.name.to_lowercase().contains(&q))
        .collect();
    hits.sort_by(|a, b| b.population.cmp(&a.population).then_with(|| a.name.cmp(&b.name)));
    hits.truncate(limit);
    hits
}
