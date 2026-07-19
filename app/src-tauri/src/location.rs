//! Location capture and location-aware memory infrastructure.
//!
//! The desktop backend does not read GPS sensors directly — that is the mobile
//! platform's job. This module provides the cloud communication layer (reverse
//! geocoding, location-memory CRUD via the Cloudflare Worker) plus pure,
//! testable filtering logic (geohash encoding and a haversine-based
//! significant-movement filter).

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// A single location sample attached to (or candidate for) a memory.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LocationMemory {
    pub id: String,
    pub memory_id: Option<String>,
    pub lat: f64,
    pub lng: f64,
    pub accuracy: Option<f64>,
    pub place_label: Option<String>,
    pub place_category: Option<String>,
    pub timestamp: i64,
    pub created_at: i64,
}

#[derive(Deserialize)]
struct LocationMemoryListResponse {
    memories: Vec<LocationMemory>,
}

/// User-facing location capture preferences.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LocationConfig {
    pub enabled: bool,
    pub precise: bool,
    /// `"significant"` (default) or `"continuous"`.
    pub capture_mode: String,
}

fn default_capture_mode() -> String {
    "significant".to_string()
}

impl Default for LocationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            precise: true,
            capture_mode: default_capture_mode(),
        }
    }
}

impl LocationConfig {
    /// Read the location config from a settings JSON value, applying defaults
    /// for any missing fields.
    pub fn from_settings(settings: &serde_json::Value) -> Self {
        let cfg = settings.pointer("/locationConfig");
        Self {
            enabled: cfg
                .and_then(|v| v.get("enabled"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            precise: cfg
                .and_then(|v| v.get("precise"))
                .and_then(|v| v.as_bool())
                .unwrap_or(true),
            capture_mode: cfg
                .and_then(|v| v.get("captureMode"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("significant")
                .to_string(),
        }
    }

    /// Serialize the config into a JSON object suitable for storing under
    /// `/locationConfig` in settings.
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({
            "enabled": self.enabled,
            "precise": self.precise,
            "captureMode": self.capture_mode,
        })
    }
}

/// Result of a reverse-geocode lookup against the cloud Worker.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ReverseGeocodeResult {
    pub place_label: Option<String>,
    pub place_category: Option<String>,
    pub geohash: Option<String>,
    pub attribution: Option<String>,
}

fn api_base() -> String {
    std::env::var("OMI_DESKTOP_API_URL")
        .unwrap_or_else(|_| "https://desktop-api.omi.me".to_string())
        .trim_end_matches('/')
        .to_string()
}

/// Reverse-geocode a coordinate via the cloud Worker.
pub async fn reverse_geocode(
    auth_token: &str,
    lat: f64,
    lng: f64,
    accuracy: Option<f64>,
) -> Result<ReverseGeocodeResult, String> {
    let url = format!("{}/v1/geocode/reverse", api_base());
    let body = serde_json::json!({
        "lat": lat,
        "lng": lng,
        "accuracy": accuracy,
    });
    let response = reqwest::Client::new()
        .post(&url)
        .bearer_auth(auth_token)
        .json(&body)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Reverse geocode request failed: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("Reverse geocode response was not readable: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Reverse geocode failed ({status}): {}",
            text.chars().take(240).collect::<String>()
        ));
    }
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("Reverse geocode response was not valid JSON: {e}"))?;
    Ok(ReverseGeocodeResult {
        place_label: value
            .get("place_label")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        place_category: value
            .get("place_category")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        geohash: value
            .get("geohash")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        attribution: value
            .get("attribution")
            .and_then(|v| v.as_str())
            .map(str::to_string),
    })
}

/// Store a location memory in the cloud. Returns the stored memory ID.
pub async fn store_location_memory(
    auth_token: &str,
    memory: &LocationMemory,
) -> Result<String, String> {
    let url = format!("{}/v1/memories/location", api_base());
    let response = reqwest::Client::new()
        .post(&url)
        .bearer_auth(auth_token)
        .json(memory)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Store location memory request failed: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("Store location memory response was not readable: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "Store location memory failed ({status}): {}",
            text.chars().take(240).collect::<String>()
        ));
    }
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| format!("Store location memory response was not valid JSON: {e}"))?;
    value
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| "Store location memory response did not contain an id".into())
}

/// List location memories since a timestamp, up to `limit` results.
pub async fn list_location_memories(
    auth_token: &str,
    since: i64,
    limit: u32,
) -> Result<Vec<LocationMemory>, String> {
    let url = format!(
        "{}/v1/memories/locations?since={}&limit={}",
        api_base(),
        since,
        limit
    );
    let response = reqwest::Client::new()
        .get(&url)
        .bearer_auth(auth_token)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("List location memories request failed: {e}"))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| format!("List location memories response was not readable: {e}"))?;
    if !status.is_success() {
        return Err(format!(
            "List location memories failed ({status}): {}",
            text.chars().take(240).collect::<String>()
        ));
    }
    serde_json::from_str::<LocationMemoryListResponse>(&text)
        .map(|response| response.memories)
        .map_err(|e| format!("List location memories response was not valid JSON: {e}"))
}

/// Delete a location memory by ID.
pub async fn delete_location_memory(auth_token: &str, id: &str) -> Result<(), String> {
    let url = format!("{}/v1/memories/locations/{}", api_base(), id);
    let response = reqwest::Client::new()
        .delete(&url)
        .bearer_auth(auth_token)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("Delete location memory request failed: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        let text = response
            .text()
            .await
            .map_err(|e| format!("Delete location memory response was not readable: {e}"))?;
        return Err(format!(
            "Delete location memory failed ({status}): {}",
            text.chars().take(240).collect::<String>()
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Pure helpers
// ---------------------------------------------------------------------------

const GEOHASH_BASE32: &[u8] = b"0123456789bcdefghjkmnpqrstuvwxyz";

/// Encode a coordinate into a standard base32 geohash of the requested
/// precision.
pub fn encode_geohash(lat: f64, lng: f64, precision: usize) -> String {
    let mut lat_range = (-90.0f64, 90.0f64);
    let mut lng_range = (-180.0f64, 180.0f64);
    let mut hash = String::with_capacity(precision);
    let mut bit = 0u8;
    let mut byte: u8 = 0;
    let mut even = true; // start with longitude bit
    while hash.len() < precision {
        if even {
            let mid = (lng_range.0 + lng_range.1) / 2.0;
            if lng >= mid {
                byte |= 1 << (4 - bit);
                lng_range.0 = mid;
            } else {
                lng_range.1 = mid;
            }
        } else {
            let mid = (lat_range.0 + lat_range.1) / 2.0;
            if lat >= mid {
                byte |= 1 << (4 - bit);
                lat_range.0 = mid;
            } else {
                lat_range.1 = mid;
            }
        }
        even = !even;
        bit += 1;
        if bit == 5 {
            hash.push(GEOHASH_BASE32[byte as usize] as char);
            bit = 0;
            byte = 0;
        }
    }
    hash
}

/// Great-circle distance between two coordinates in meters (haversine).
#[allow(dead_code)]
pub fn haversine_meters(a: (f64, f64), b: (f64, f64)) -> f64 {
    const EARTH_RADIUS_M: f64 = 6_371_000.0;
    let to_rad = |deg: f64| deg * std::f64::consts::PI / 180.0;
    let lat1 = to_rad(a.0);
    let lat2 = to_rad(b.0);
    let dlat = to_rad(b.0 - a.0);
    let dlng = to_rad(b.1 - a.1);
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlng / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().asin()
}

/// Returns true when a new location sample should be recorded.
///
/// The first-ever sample (no previous location) always records. Subsequent
/// samples record only when they are at least `min_distance_meters` away from
/// the previous one (100 m by default for significant-change mode).
#[allow(dead_code)]
pub fn should_record_location(
    prev: Option<(f64, f64)>,
    new: (f64, f64),
    min_distance_meters: f64,
) -> bool {
    match prev {
        None => true,
        Some(prev) => haversine_meters(prev, new) >= min_distance_meters,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_geohash_known_coordinate() {
        // San Francisco: lat 37.7749, lng -122.4194
        let hash = encode_geohash(37.7749, -122.4194, 7);
        assert_eq!(hash, "9q8yyk8");
    }

    #[test]
    fn encode_geohash_short_precision() {
        let hash = encode_geohash(37.7749, -122.4194, 5);
        assert_eq!(hash, "9q8yy");
    }

    #[test]
    fn encode_geohash_zero_coordinate() {
        let hash = encode_geohash(0.0, 0.0, 5);
        assert_eq!(hash, "s0000");
    }

    #[test]
    fn should_record_returns_true_for_first_location() {
        assert!(should_record_location(None, (37.7749, -122.4194), 100.0));
    }

    #[test]
    fn should_record_returns_false_for_nearby_location() {
        // ~11 meters apart — below the 100 m threshold.
        let prev = (37.7749, -122.4194);
        let nearby = (37.7750, -122.4194);
        assert!(!should_record_location(Some(prev), nearby, 100.0));
    }

    #[test]
    fn should_record_returns_true_for_far_location() {
        // San Francisco to Oakland is well over 100 m.
        let prev = (37.7749, -122.4194);
        let far = (37.8044, -122.2712);
        assert!(should_record_location(Some(prev), far, 100.0));
    }

    #[test]
    fn location_config_uses_defaults_for_missing_config() {
        let settings = serde_json::json!({});
        let config = LocationConfig::from_settings(&settings);
        assert!(!config.enabled);
        assert!(config.precise);
        assert_eq!(config.capture_mode, "significant");
    }

    #[test]
    fn location_config_reads_provided_values() {
        let settings = serde_json::json!({
            "locationConfig": {
                "enabled": true,
                "precise": false,
                "captureMode": "continuous"
            }
        });
        let config = LocationConfig::from_settings(&settings);
        assert!(config.enabled);
        assert!(!config.precise);
        assert_eq!(config.capture_mode, "continuous");
    }

    #[test]
    fn haversine_zero_for_same_point() {
        let p = (37.7749, -122.4194);
        assert_eq!(haversine_meters(p, p), 0.0);
    }

    #[test]
    fn parses_worker_location_list_response() {
        let response: LocationMemoryListResponse = serde_json::from_str(
            r#"{"memories":[{"id":"location-1","memory_id":null,"lat":37.7749,"lng":-122.4194,"accuracy":null,"place_label":"San Francisco","place_category":null,"timestamp":1700000000,"created_at":1700000001}],"total":1}"#,
        )
        .unwrap();
        assert_eq!(response.memories.len(), 1);
        assert_eq!(response.memories[0].created_at, 1_700_000_001);
    }
}
