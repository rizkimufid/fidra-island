//! One-shot IP geolocation resolver and Indonesian/UTC timezone formatters.
//!
//! Fetches the user's approximate city, coordinates, and UTC offset on demand
//! (once at startup and whenever the user clicks Relocate) using a shared
//! `OnceLock<ureq::Agent>` on a background thread so the UI never blocks.

use super::GeoLocation;
use crate::logging;
use serde::Deserialize;
use std::sync::OnceLock;
use std::time::Duration;

const USER_AGENT: &str = concat!(
    "FidraIsland/",
    env!("CARGO_PKG_VERSION"),
    " (Windows Desktop Media Controller)"
);

/// Resolved geographic coordinates and city label from geolocation lookup.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedLocation {
    /// Latitude, longitude, and UTC offset in hours.
    pub geo: GeoLocation,
    /// Human-readable city or region name (e.g. `"Bandung"`, `"DKI Jakarta"`).
    pub city_name: String,
}

fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .user_agent(USER_AGENT)
            .build()
            .into()
    })
}

/// Resolves the current location using an ordered chain of free IP geolocation providers.
///
/// Intended to be invoked strictly from a background thread (never on the Slint UI thread).
pub fn fetch_current_location() -> Option<DetectedLocation> {
    if let Some(loc) = fetch_from_ipwhois() {
        return Some(loc);
    }
    if let Some(loc) = fetch_from_ipapi() {
        return Some(loc);
    }
    if let Some(loc) = fetch_from_geojs() {
        return Some(loc);
    }
    logging::warn(
        "prayer::location",
        "All geolocation providers failed; retaining saved/default location",
    );
    None
}

/// Returns the short timezone abbreviation (e.g. `"WIB"`, `"WITA"`, `"WIT"`, or `"UTC+5:30"`).
pub fn timezone_abbr(offset_hours: f64) -> String {
    let total_mins = (offset_hours * 60.0).round() as i32;
    match total_mins {
        420 => "WIB".to_string(),
        480 => "WITA".to_string(),
        540 => "WIT".to_string(),
        _ => format_utc_offset(total_mins),
    }
}

/// Returns the footer timezone display string (e.g. `"Waktu Indonesia Barat"`).
pub fn timezone_full_label(offset_hours: f64) -> String {
    let total_mins = (offset_hours * 60.0).round() as i32;
    match total_mins {
        420 => "Waktu Indonesia Barat".to_string(),
        480 => "Waktu Indonesia Tengah".to_string(),
        540 => "Waktu Indonesia Timur".to_string(),
        _ => format_utc_offset(total_mins),
    }
}

/// Formats the header location string as `"<City> (<TZ>)"`.
pub fn format_location_header(city_name: &str, offset_hours: f64) -> String {
    let city = city_name.trim();
    let display_city = if city.is_empty() {
        "Lokasi Lokal"
    } else {
        city
    };
    format!("{display_city} ({})", timezone_abbr(offset_hours))
}

fn format_utc_offset(total_mins: i32) -> String {
    let sign = if total_mins >= 0 { '+' } else { '-' };
    let abs_mins = total_mins.abs();
    let hours = abs_mins / 60;
    let mins = abs_mins % 60;
    if mins == 0 {
        format!("UTC{sign}{hours}")
    } else {
        format!("UTC{sign}{hours}:{mins:02}")
    }
}

fn is_valid_coords(lat: f64, lon: f64) -> bool {
    lat.is_finite()
        && lon.is_finite()
        && (-90.0..=90.0).contains(&lat)
        && (-180.0..=180.0).contains(&lon)
}

fn pick_city(city: Option<String>, region: Option<String>) -> String {
    for candidate in [city, region].into_iter().flatten() {
        let trimmed = candidate.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "Lokasi Lokal".to_string()
}

fn offset_from_iana_or_lon(tz_name: Option<&str>, lon: f64) -> f64 {
    match tz_name {
        Some("Asia/Jakarta" | "Asia/Pontianak" | "Asia/Bangkok" | "Asia/Ho_Chi_Minh") => 7.0,
        Some("Asia/Makassar" | "Asia/Singapore" | "Asia/Kuala_Lumpur") => 8.0,
        Some("Asia/Jayapura" | "Asia/Tokyo" | "Asia/Seoul") => 9.0,
        _ => (lon / 15.0).round().clamp(-12.0, 14.0),
    }
}

#[derive(Deserialize)]
struct IpWhoIsResponse {
    success: Option<bool>,
    city: Option<String>,
    region: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    timezone: Option<IpWhoIsTimezone>,
}

#[derive(Deserialize)]
struct IpWhoIsTimezone {
    offset: Option<i64>,
    id: Option<String>,
}

fn fetch_from_ipwhois() -> Option<DetectedLocation> {
    let body = http_agent()
        .get("https://ipwho.is/")
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    parse_ipwhois_json(&body)
}

fn parse_ipwhois_json(body: &str) -> Option<DetectedLocation> {
    let resp: IpWhoIsResponse = serde_json::from_str(body).ok()?;
    if resp.success == Some(false) {
        return None;
    }
    let lat = resp.latitude?;
    let lon = resp.longitude?;
    if !is_valid_coords(lat, lon) {
        return None;
    }
    let tz_offset = resp
        .timezone
        .as_ref()
        .and_then(|tz| tz.offset.map(|s| s as f64 / 3600.0))
        .unwrap_or_else(|| {
            let id = resp.timezone.as_ref().and_then(|tz| tz.id.as_deref());
            offset_from_iana_or_lon(id, lon)
        });
    Some(DetectedLocation {
        geo: GeoLocation {
            latitude: lat,
            longitude: lon,
            timezone_offset: tz_offset,
        },
        city_name: pick_city(resp.city, resp.region),
    })
}

#[derive(Deserialize)]
struct IpApiResponse {
    status: Option<String>,
    city: Option<String>,
    #[serde(rename = "regionName")]
    region_name: Option<String>,
    lat: Option<f64>,
    lon: Option<f64>,
    offset: Option<i64>,
    timezone: Option<String>,
}

fn fetch_from_ipapi() -> Option<DetectedLocation> {
    let body = http_agent()
        .get("http://ip-api.com/json/?fields=status,city,regionName,lat,lon,offset,timezone")
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    parse_ipapi_json(&body)
}

fn parse_ipapi_json(body: &str) -> Option<DetectedLocation> {
    let resp: IpApiResponse = serde_json::from_str(body).ok()?;
    if resp.status.as_deref() != Some("success") {
        return None;
    }
    let lat = resp.lat?;
    let lon = resp.lon?;
    if !is_valid_coords(lat, lon) {
        return None;
    }
    let tz_offset = resp
        .offset
        .map(|s| s as f64 / 3600.0)
        .unwrap_or_else(|| offset_from_iana_or_lon(resp.timezone.as_deref(), lon));
    Some(DetectedLocation {
        geo: GeoLocation {
            latitude: lat,
            longitude: lon,
            timezone_offset: tz_offset,
        },
        city_name: pick_city(resp.city, resp.region_name),
    })
}

#[derive(Deserialize)]
struct GeoJsResponse {
    city: Option<String>,
    region: Option<String>,
    latitude: Option<String>,
    longitude: Option<String>,
    timezone: Option<String>,
}

fn fetch_from_geojs() -> Option<DetectedLocation> {
    let body = http_agent()
        .get("https://get.geojs.io/v1/ip/geo.json")
        .call()
        .ok()?
        .body_mut()
        .read_to_string()
        .ok()?;
    parse_geojs_json(&body)
}

fn parse_geojs_json(body: &str) -> Option<DetectedLocation> {
    let resp: GeoJsResponse = serde_json::from_str(body).ok()?;
    let lat: f64 = resp.latitude?.parse().ok()?;
    let lon: f64 = resp.longitude?.parse().ok()?;
    if !is_valid_coords(lat, lon) {
        return None;
    }
    let tz_offset = offset_from_iana_or_lon(resp.timezone.as_deref(), lon);
    Some(DetectedLocation {
        geo: GeoLocation {
            latitude: lat,
            longitude: lon,
            timezone_offset: tz_offset,
        },
        city_name: pick_city(resp.city, resp.region),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipwhois_payload() {
        let json = r#"{
            "success": true,
            "city": "Bandung",
            "region": "West Java",
            "latitude": -6.9175,
            "longitude": 107.6191,
            "timezone": { "id": "Asia/Jakarta", "offset": 25200 }
        }"#;
        let loc = parse_ipwhois_json(json).expect("valid ipwhois payload");
        assert_eq!(loc.city_name, "Bandung");
        assert!((loc.geo.latitude - (-6.9175)).abs() < 1e-6);
        assert!((loc.geo.longitude - 107.6191).abs() < 1e-6);
        assert!((loc.geo.timezone_offset - 7.0).abs() < 1e-6);
    }

    #[test]
    fn rejects_failed_ipwhois_payload() {
        let json = r#"{"success": false, "message": "rate limited"}"#;
        assert!(parse_ipwhois_json(json).is_none());
    }

    #[test]
    fn parses_ipapi_payload() {
        let json = r#"{
            "status": "success",
            "city": "Makassar",
            "regionName": "South Sulawesi",
            "lat": -5.1477,
            "lon": 119.4327,
            "offset": 28800,
            "timezone": "Asia/Makassar"
        }"#;
        let loc = parse_ipapi_json(json).expect("valid ip-api payload");
        assert_eq!(loc.city_name, "Makassar");
        assert!((loc.geo.timezone_offset - 8.0).abs() < 1e-6);
    }

    #[test]
    fn parses_geojs_payload_and_maps_indonesia_tz() {
        let json = r#"{
            "city": "Jayapura",
            "region": "Papua",
            "latitude": "-2.5916",
            "longitude": "140.6690",
            "timezone": "Asia/Jayapura"
        }"#;
        let loc = parse_geojs_json(json).expect("valid geojs payload");
        assert_eq!(loc.city_name, "Jayapura");
        assert!((loc.geo.timezone_offset - 9.0).abs() < 1e-6);
    }

    #[test]
    fn formats_indonesian_and_utc_timezones() {
        assert_eq!(timezone_abbr(7.0), "WIB");
        assert_eq!(timezone_abbr(8.0), "WITA");
        assert_eq!(timezone_abbr(9.0), "WIT");
        assert_eq!(timezone_abbr(5.5), "UTC+5:30");
        assert_eq!(timezone_abbr(-4.0), "UTC-4");

        assert_eq!(timezone_full_label(7.0), "Waktu Indonesia Barat");
        assert_eq!(timezone_full_label(8.0), "Waktu Indonesia Tengah");
        assert_eq!(timezone_full_label(9.0), "Waktu Indonesia Timur");
        assert_eq!(format_location_header("Surabaya", 7.0), "Surabaya (WIB)");
    }
}
