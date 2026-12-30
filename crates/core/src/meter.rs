//! Electricity meter status parsing, consumption metrics, and 24-hour power trend calculation.
use crate::date::{Date, DAY};
use serde_json::Value;

/// Default local service address for the meter bridge API.
pub const DEFAULT_URL: &str = "http://127.0.0.1:8765";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoadLevel {
    #[default]
    Normal,
    Elevated,
    Surge,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnvSensor {
    pub label: String,
    pub temperature_c: Option<f64>,
    pub humidity_pct: Option<f64>,
    pub queried_at: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    at: i64,
    kwh: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeterStatus {
    pub kwh: Option<f64>,
    pub queried_at: Option<String>,
    pub last_error: Option<String>,
    pub relay_holding: bool,
    pub watts: Option<f64>,
    pub avg_watts_24h: Option<f64>,
    pub used_1h: Option<f64>,
    pub used_24h: Option<f64>,
    pub eta_hours: Option<f64>,
    pub load_level: LoadLevel,
    pub load_ratio: Option<f64>,
    /// Normalized 0.0..=1.0 power samples across the recent history window (up to 24 buckets).
    pub sparkline: Vec<f32>,
    pub sparkline_peak_w: f64,
    pub sparkline_hours: f64,
    pub sensors: Vec<EnvSensor>,
    pub samples: usize,
}

impl MeterStatus {
    /// 0 = normal, 1 = low warning, 2 = critical alert.
    pub fn severity(&self) -> u8 {
        let low_kwh = self.kwh.is_some_and(|v| v < 10.0);
        let crit_kwh = self.kwh.is_some_and(|v| v < 3.0);
        let low_eta = self.eta_hours.is_some_and(|h| h < 24.0);
        let crit_eta = self.eta_hours.is_some_and(|h| h < 6.0);
        if crit_kwh || crit_eta {
            2
        } else if low_kwh || low_eta {
            1
        } else {
            0
        }
    }

    /// Short `HH:MM` clock string from `queried_at`, if available.
    pub fn updated_clock(&self) -> Option<String> {
        self.queried_at.as_deref().and_then(clock_hhmm)
    }

    /// Progress fill (0..=1) against a practical 50 kWh reference scale.
    pub fn level_ratio(&self) -> f32 {
        self.kwh.map_or(0.0, |v| (v / 50.0).clamp(0.0, 1.0) as f32)
    }
}

/// Normalize a user-entered HTTP/HTTPS service address.
pub fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("http://{trimmed}")
    }
}

/// Candidate JSON status endpoints to try for a configured base URL.
pub fn status_endpoints(base: &str) -> Vec<String> {
    let norm = normalize_url(base);
    if norm.is_empty() {
        return vec![];
    }
    if norm.ends_with("/api/status") || norm.ends_with("/status") {
        return vec![norm];
    }
    vec![format!("{norm}/api/status"), format!("{norm}/status")]
}

/// Endpoint for triggering an immediate on-demand meter poll.
pub fn query_endpoint(base: &str) -> Option<String> {
    let root = service_root(base)?;
    Some(format!("{root}/api/query"))
}

/// Root web page URL for opening the dashboard in a browser.
pub fn web_url(base: &str) -> Option<String> {
    let root = service_root(base)?;
    Some(format!("{root}/"))
}

fn service_root(base: &str) -> Option<String> {
    let norm = normalize_url(base);
    if norm.is_empty() {
        return None;
    }
    let root = norm.strip_suffix("/api/status").or_else(|| norm.strip_suffix("/status")).unwrap_or(&norm);
    Some(root.trim_end_matches('/').to_string())
}

/// Format remaining kWh cleanly (`34.29` below 100, `128.4` at/above 100).
pub fn format_kwh_number(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// Compact kWh number for narrow upright bars (`34.3`, `9.8`, `128`).
pub fn format_kwh_compact(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// Format power in W or kW.
pub fn format_watts(w: f64) -> String {
    let w = w.max(0.0);
    if w >= 1000.0 {
        format!("{:.2} kW", w / 1000.0)
    } else {
        format!("{:.0} W", w.round())
    }
}

/// Parse ISO-8601 local timestamp strings such as `2026-12-20T21:30:06` or `2026-12-20 21:30:06.123+08:00`.
pub fn parse_iso_secs(raw: &str) -> Option<i64> {
    let s = raw.trim();
    let sep = s.find(['T', ' '])?;
    let d = Date::parse(&s[..sep])?;
    let time = s[sep + 1..].split(['.', 'Z', 'z', '+', '-']).next()?;
    let mut parts = time.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let sec: i64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    if !(0..24).contains(&h) || !(0..60).contains(&m) || !(0..=60).contains(&sec) {
        return None;
    }
    Some(d.days() * DAY + h * 3600 + m * 60 + sec)
}

/// Extract `HH:MM` from an ISO-8601 timestamp.
pub fn clock_hhmm(raw: &str) -> Option<String> {
    let s = raw.trim();
    let sep = s.find(['T', ' '])?;
    let time = s[sep + 1..].split(['.', 'Z', 'z', '+', '-']).next()?;
    let mut parts = time.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

fn read_kwh(obj: &Value) -> Option<f64> {
    if let Some(cf) = obj.get("candidate_fields") {
        if let Some(v) = cf.get("remaining_kwh").and_then(Value::as_f64).filter(|v| v.is_finite()) {
            return Some(v);
        }
        if let Some(v) = cf.get("remaining_kwh_guess").and_then(Value::as_f64).filter(|v| v.is_finite()) {
            return Some(v);
        }
    }
    obj.get("remaining_kwh")
        .or_else(|| obj.get("kwh"))
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
}

fn read_text(obj: &Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

/// Parse JSON from either `/api/status` (full local API) or `/status` (compact Tailscale relay).
pub fn parse_status_json(body: &str) -> Result<MeterStatus, String> {
    let root: Value = serde_json::from_str(body).map_err(|e| format!("Invalid JSON: {e}"))?;
    if !root.is_object() {
        return Err("Expected JSON object".into());
    }
    let mut out = MeterStatus {
        last_error: read_text(&root, "last_error"),
        relay_holding: root.get("relay_holding").and_then(Value::as_bool).unwrap_or(false),
        ..Default::default()
    };

    if let Some(last) = root.get("last_result").filter(|v| v.is_object()) {
        out.kwh = read_kwh(last);
        out.queried_at = read_text(last, "queried_at");
    } else {
        out.kwh = read_kwh(&root);
        out.queried_at = read_text(&root, "queried_at");
    }

    let mut samples = Vec::new();
    if let Some(arr) = root.get("history").and_then(Value::as_array) {
        for item in arr {
            if let (Some(at), Some(kwh)) = (read_text(item, "queried_at").and_then(|s| parse_iso_secs(&s)), read_kwh(item)) {
                samples.push(Sample { at, kwh });
            }
        }
    }
    if let (Some(at), Some(kwh)) = (out.queried_at.as_deref().and_then(parse_iso_secs), out.kwh) {
        samples.push(Sample { at, kwh });
    }
    samples.sort_by_key(|s| s.at);
    samples.dedup_by_key(|s| s.at);
    out.samples = samples.len();

    if out.kwh.is_none() {
        if let Some(last) = samples.last() {
            out.kwh = Some(last.kwh);
        }
    }

    compute_metrics(&mut out, &samples);

    if let Some(sensors) = root.get("environment").and_then(|e| e.get("sensors")).and_then(Value::as_array) {
        for (i, s) in sensors.iter().enumerate() {
            let label = read_text(s, "label")
                .or_else(|| read_text(s, "name"))
                .unwrap_or_else(|| format!("#{}", i + 1));
            let temperature_c = s.get("temperature_c").and_then(Value::as_f64).filter(|v| v.is_finite());
            let humidity_pct = s.get("humidity_pct").and_then(Value::as_f64).filter(|v| v.is_finite());
            if temperature_c.is_some() || humidity_pct.is_some() {
                out.sensors.push(EnvSensor { label, temperature_c, humidity_pct, queried_at: read_text(s, "queried_at") });
            }
        }
    }

    Ok(out)
}

/// Consumption (kWh) and covered duration (seconds) across `[start_at, end_at]`, ignoring recharge jumps.
fn window_consumption(samples: &[Sample], start_at: i64, end_at: i64) -> Option<(f64, f64)> {
    if samples.len() < 2 || end_at <= start_at {
        return None;
    }
    let mut used = 0.0;
    let mut covered = 0.0;
    for pair in samples.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b.at <= a.at || b.at <= start_at || a.at >= end_at {
            continue;
        }
        let seg_s = (b.at - a.at) as f64;
        let lo = a.at.max(start_at);
        let hi = b.at.min(end_at);
        if hi <= lo {
            continue;
        }
        let frac = (hi - lo) as f64 / seg_s;
        covered += (hi - lo) as f64;
        let drop = a.kwh - b.kwh;
        if drop > 0.0 {
            used += drop * frac;
        }
    }
    (covered > 0.0).then_some((used, covered))
}

fn compute_metrics(out: &mut MeterStatus, samples: &[Sample]) {
    let Some(last) = samples.last().copied() else { return };
    if samples.len() < 2 {
        return;
    }

    // Recent watts: prefer the shortest recent tail covering >= 3 minutes with non-zero drop,
    // falling back to a 30-minute window so standby reads 0 W cleanly.
    let mut recent_w = None;
    for window_secs in [600i64, 1800, 3600] {
        if let Some((used, secs)) = window_consumption(samples, last.at - window_secs, last.at) {
            if secs >= 180.0 {
                let w = used / (secs / 3600.0) * 1000.0;
                if used > 0.0 || window_secs >= 1800 {
                    recent_w = Some(w);
                    break;
                }
            }
        }
    }
    out.watts = recent_w;

    // Last 1h consumption (require >= 42 minutes of coverage).
    if let Some((used, secs)) = window_consumption(samples, last.at - 3600, last.at) {
        if secs >= 42.0 * 60.0 {
            out.used_1h = Some(used);
        }
    }

    // Last 24h consumption (require >= 20 hours for a full 24h figure,
    // while still estimating average burn rate whenever >= 30 minutes exist).
    let mut avg_rate_kwh_h = None;
    if let Some((used, secs)) = window_consumption(samples, last.at - DAY, last.at) {
        let hours = secs / 3600.0;
        if hours >= 0.5 {
            avg_rate_kwh_h = Some(used / hours);
            out.avg_watts_24h = Some((used / hours) * 1000.0);
        }
        if hours >= 20.0 {
            out.used_24h = Some(used);
        }
    }

    // Estimated remaining hours.
    let rate = avg_rate_kwh_h.or_else(|| out.watts.map(|w| w / 1000.0));
    if let (Some(kwh), Some(rate)) = (out.kwh, rate) {
        if kwh > 0.0 && rate > 0.01 {
            out.eta_hours = Some((kwh / rate).min(9999.0));
        }
    }

    // Load spike detection relative to 24h average (min 80W baseline).
    if let (Some(now_w), Some(avg_w)) = (out.watts, out.avg_watts_24h) {
        let base = avg_w.max(80.0);
        let ratio = now_w / base;
        let inc_kw = (now_w - base) / 1000.0;
        out.load_ratio = Some(ratio);
        out.load_level = if ratio >= 1.8 && inc_kw >= 0.30 {
            LoadLevel::Surge
        } else if ratio >= 1.35 && inc_kw >= 0.15 {
            LoadLevel::Elevated
        } else {
            LoadLevel::Normal
        };
    }

    // Build 24-bucket power sparkline across up to 24h of available history.
    let first = samples[0];
    let total_secs = (last.at - first.at).min(DAY);
    if total_secs >= 600 {
        let start = last.at - total_secs;
        let buckets = 24usize;
        let step = total_secs as f64 / buckets as f64;
        let mut raw = Vec::with_capacity(buckets);
        for i in 0..buckets {
            let b0 = start + (i as f64 * step).floor() as i64;
            let b1 = if i + 1 == buckets { last.at } else { start + ((i + 1) as f64 * step).floor() as i64 };
            let w = window_consumption(samples, b0, b1)
                .filter(|(_, s)| *s > 0.0)
                .map(|(u, s)| u / (s / 3600.0) * 1000.0)
                .unwrap_or(0.0);
            raw.push(w);
        }
        let peak = raw.iter().copied().fold(0.0_f64, f64::max);
        let scale = peak.max(100.0);
        out.sparkline_peak_w = peak;
        out.sparkline_hours = total_secs as f64 / 3600.0;
        out.sparkline = raw.into_iter().map(|w| (w / scale).clamp(0.0, 1.0) as f32).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_api_status_and_ignores_recharge_jump() {
        let json = r#"{
            "last_result": {
                "queried_at": "2026-12-20T22:00:00",
                "candidate_fields": { "remaining_kwh": 49.50 }
            },
            "last_error": null,
            "history": [
                { "queried_at": "2026-12-19T22:00:00", "candidate_fields": { "remaining_kwh": 10.00 } },
                { "queried_at": "2026-12-20T10:00:00", "candidate_fields": { "remaining_kwh": 7.00 } },
                { "queried_at": "2026-12-20T10:10:00", "candidate_fields": { "remaining_kwh": 57.00 } },
                { "queried_at": "2026-12-20T21:00:00", "candidate_fields": { "remaining_kwh": 50.00 } },
                { "queried_at": "2026-12-20T21:30:00", "candidate_fields": { "remaining_kwh": 49.75 } },
                { "queried_at": "2026-12-20T22:00:00", "candidate_fields": { "remaining_kwh": 49.50 } }
            ],
            "environment": {
                "sensors": [
                    { "label": "温湿度 1", "temperature_c": 21.4, "humidity_pct": 48.0, "queried_at": "2026-12-20T21:59:00" },
                    { "label": "温湿度 2", "temperature_c": 20.8, "humidity_pct": 52.0 }
                ]
            }
        }"#;
        let m = parse_status_json(json).unwrap();
        assert_eq!(m.kwh, Some(49.50));
        assert_eq!(m.updated_clock().as_deref(), Some("22:00"));
        assert!((m.watts.unwrap() - 500.0).abs() < 1.0, "watts={:?}", m.watts);
        assert!((m.used_1h.unwrap() - 0.50).abs() < 0.01, "1h={:?}", m.used_1h);
        // 3.0 + 7.0 + 0.5 = 10.5 kWh consumed, recharge +50.0 ignored
        assert!((m.used_24h.unwrap() - 10.50).abs() < 0.05, "24h={:?}", m.used_24h);
        assert_eq!(m.sparkline.len(), 24);
        assert_eq!(m.sensors.len(), 2);
        assert_eq!(m.sensors[0].label, "温湿度 1");
        assert_eq!(m.severity(), 0);
    }

    #[test]
    fn parses_compact_relay_status() {
        let json = r#"{"ok": true, "kwh": 2.45, "queried_at": "2026-12-20 09:15:30", "last_error": null, "relay_holding": true}"#;
        let m = parse_status_json(json).unwrap();
        assert_eq!(m.kwh, Some(2.45));
        assert_eq!(m.updated_clock().as_deref(), Some("09:15"));
        assert!(m.relay_holding);
        assert_eq!(m.severity(), 2);
    }

    #[test]
    fn normalizes_urls_and_builds_endpoints() {
        assert_eq!(normalize_url(" 127.0.0.1:8765/ "), "http://127.0.0.1:8765");
        assert_eq!(normalize_url("https://meter.example.com/"), "https://meter.example.com");
        assert_eq!(normalize_url("   "), "");
        assert_eq!(status_endpoints("127.0.0.1:8765"), vec!["http://127.0.0.1:8765/api/status", "http://127.0.0.1:8765/status"]);
        assert_eq!(status_endpoints("http://100.64.1.2:18765/status"), vec!["http://100.64.1.2:18765/status"]);
        assert_eq!(query_endpoint("http://127.0.0.1:8765/api/status").as_deref(), Some("http://127.0.0.1:8765/api/query"));
        assert_eq!(web_url("http://127.0.0.1:8765/api/status").as_deref(), Some("http://127.0.0.1:8765/"));
    }

    #[test]
    fn formats_values_compactly() {
        assert_eq!(format_kwh_number(34.29), "34.29");
        assert_eq!(format_kwh_number(128.44), "128.4");
        assert_eq!(format_kwh_compact(34.29), "34.3");
        assert_eq!(format_kwh_compact(128.44), "128");
        assert_eq!(format_watts(245.4), "245 W");
        assert_eq!(format_watts(1420.0), "1.42 kW");
    }
}
