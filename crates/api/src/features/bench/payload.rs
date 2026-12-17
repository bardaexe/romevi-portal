// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The benchmark payload's checks ([`validate_text`]) and the key a session is kept under
//! ([`contribution_key`]).
//!
//! The checks are the launcher's (src-tauri/src/bench.rs) and run in the same order on the same
//! shared fixtures (`tests/bench/`), so a payload the launcher offers is one the portal takes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

use serde_json::Value;

use super::gpu;

/// The payload's schema version.
pub const VERSION: u64 = 2;
/// The schema, served at `GET /api/v1/bench/schema`.
pub const SCHEMA: &str = include_str!("bench-v2.schema.json");
/// The largest payload text taken, in UTF-8 bytes.
pub const MAX_BYTES: usize = 8192;
/// The lowest and highest frame rate of each band: 60+, 30-60, 20-30, 10-20, 5-10, under 5.
const BAND_FLOORS: [f64; 6] = [60.0, 30.0, 20.0, 10.0, 5.0, 0.0];
const BAND_CEILINGS: [f64; 6] = [1000.0, 60.0, 30.0, 20.0, 10.0, 5.0];
/// Tolerance for values rounded to one decimal.
const ROUNDING: f64 = 0.05 + 1e-9;
/// What the bands' percentages may sum to, each being rounded to a whole point.
const BANDS_SUM: std::ops::RangeInclusive<f64> = 99.0..=101.0;
/// How far below the 1 % low the average may fall, as a share of it.
const AVG_OVER_P1_SLACK: f64 = 0.99;
/// Readings allowed per expected reading, and readings allowed beyond that.
const READINGS_FACTOR: f64 = 2.0;
/// Readings allowed beyond twice the expected count.
const READINGS_EXTRA: f64 = 2.0;
/// How far the RAM used may exceed the RAM reported, in GB.
const RAM_SLACK_GB: f64 = 8.0;
/// How far the VRAM used may exceed the VRAM reported, in GB.
const VRAM_SLACK_GB: f64 = 0.5;

/// Why a payload is refused: a stable code (the fixtures' `invalid/<code>--<name>.json`) and a
/// detail in English.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub detail: String,
}

fn refuse<T>(code: &'static str, detail: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal {
        code,
        detail: detail.into(),
    })
}

fn schema() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(SCHEMA).unwrap_or(Value::Null))
}

/// The schema's `pattern`s, compiled once each.
fn pattern(source: &str) -> Option<regex::Regex> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, regex::Regex>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some(regex) = cache.get(source) {
        return Some(regex.clone());
    }
    let regex = regex::Regex::new(source).ok()?;
    cache.insert(source.to_owned(), regex.clone());
    Some(regex)
}

fn type_matches(value: &Value, type_name: &str) -> bool {
    match type_name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "integer" => {
            value.is_i64()
                || value.is_u64()
                || value.as_f64().is_some_and(|number| number.fract() == 0.0)
        }
        "number" => value.is_number(),
        _ => false,
    }
}

/// The subset of JSON Schema the bench schema uses, walked in the schema's own key order.
fn walk(schema: &Value, value: &Value, path: &str) -> Result<(), Refusal> {
    let at = if path.is_empty() { "(root)" } else { path };
    check_value(schema, value, path, at)?;
    let bound = |key: &str| schema.get(key).and_then(Value::as_f64);
    match value {
        Value::Null | Value::Bool(_) => Ok(()),
        Value::Number(number) => {
            let float = number.as_f64().unwrap_or(f64::NAN);
            if !float.is_finite()
                || bound("minimum").is_some_and(|limit| float < limit)
                || bound("exclusiveMinimum").is_some_and(|limit| float <= limit)
                || bound("maximum").is_some_and(|limit| float > limit)
            {
                return refuse("range", format!("{at} is out of range"));
            }
            Ok(())
        }
        Value::String(text) => walk_string(schema, text, at),
        Value::Array(items) => walk_array(schema, items, path, at),
        Value::Object(map) => walk_object(schema, map, path, at),
    }
}

/// `const`, `enum` and `type`, whatever the value.
fn check_value(schema: &Value, value: &Value, path: &str, at: &str) -> Result<(), Refusal> {
    if let Some(constant) = schema.get("const")
        && value != constant
    {
        return refuse(
            if path == "v" { "version" } else { "range" },
            format!("{at} must be {constant}"),
        );
    }
    if let Some(list) = schema.get("enum").and_then(Value::as_array)
        && !list.contains(value)
    {
        return refuse("range", format!("{at} is not one of the allowed values"));
    }
    if let Some(type_name) = schema.get("type") {
        let types: Vec<&str> = match type_name {
            Value::String(name) => vec![name.as_str()],
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        if !types.iter().any(|name| type_matches(value, name)) {
            return refuse("type", format!("{at} must be {}", types.join(" or ")));
        }
    }
    Ok(())
}

fn walk_string(schema: &Value, text: &str, at: &str) -> Result<(), Refusal> {
    let bound = |key: &str| schema.get(key).and_then(Value::as_f64);
    let length = text.chars().count() as f64;
    if bound("minLength").is_some_and(|limit| length < limit) {
        return refuse("range", format!("{at} is too short"));
    }
    if bound("maxLength").is_some_and(|limit| length > limit) {
        return refuse("range", format!("{at} is too long"));
    }
    if let Some(source) = schema.get("pattern").and_then(Value::as_str)
        && !pattern(source).is_some_and(|regex| regex.is_match(text))
    {
        return refuse("range", format!("{at} is not in the allowed form"));
    }
    Ok(())
}

fn walk_array(schema: &Value, items: &[Value], path: &str, at: &str) -> Result<(), Refusal> {
    let bound = |key: &str| schema.get(key).and_then(Value::as_f64);
    let count = items.len() as f64;
    if bound("minItems").is_some_and(|limit| count < limit)
        || bound("maxItems").is_some_and(|limit| count > limit)
    {
        return refuse("range", format!("{at} has the wrong number of items"));
    }
    if let Some(item) = schema.get("items") {
        for (i, element) in items.iter().enumerate() {
            walk(item, element, &format!("{path}[{i}]"))?;
        }
    }
    Ok(())
}

/// The required fields first, then the defined ones, each once; no others where the schema
/// says so.
fn walk_object(
    schema: &Value,
    map: &serde_json::Map<String, Value>,
    path: &str,
    at: &str,
) -> Result<(), Refusal> {
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if let Some(key) = required.iter().find(|key| !map.contains_key(**key)) {
        let dot = if path.is_empty() { "" } else { "." };
        return refuse("missing-field", format!("{path}{dot}{key} is missing"));
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    if schema.get("additionalProperties") == Some(&Value::Bool(false))
        && map
            .keys()
            .any(|key| !properties.is_some_and(|defined| defined.contains_key(key)))
    {
        return refuse(
            "unknown-field",
            format!("{at} has a field that bench-v2 does not define"),
        );
    }
    let mut walked = BTreeSet::new();
    let defined = properties
        .into_iter()
        .flat_map(|defined| defined.keys().map(String::as_str));
    for key in required.iter().copied().chain(defined) {
        if !walked.insert(key) {
            continue;
        }
        if let (Some(sub), Some(value)) = (
            properties.and_then(|defined| defined.get(key)),
            map.get(key),
        ) {
            let inner = if path.is_empty() {
                key.to_owned()
            } else {
                format!("{path}.{key}")
            };
            walk(sub, value, &inner)?;
        }
    }
    Ok(())
}

/// The lowest and highest average the bands allow: each band's true share is within one point
/// of its shown percentage.
fn avg_bounds(bands: &[f64]) -> (f64, f64) {
    let low: Vec<f64> = bands
        .iter()
        .map(|band| ((band - 1.0) / 100.0).max(0.0))
        .collect();
    let high: Vec<f64> = bands
        .iter()
        .map(|band| ((band + 1.0) / 100.0).min(1.0))
        .collect();
    let extreme = |values: &[f64; 6], order: [usize; 6]| {
        let mut share = low.clone();
        let mut left = 1.0 - share.iter().sum::<f64>();
        for i in order {
            let add = (high[i] - share[i]).min(left.max(0.0));
            share[i] += add;
            left -= add;
        }
        share
            .iter()
            .zip(values)
            .map(|(part, value)| part * value)
            .sum::<f64>()
    };
    (
        extreme(&BAND_FLOORS, [5, 4, 3, 2, 1, 0]),
        extreme(&BAND_CEILINGS, [0, 1, 2, 3, 4, 5]),
    )
}

/// Whether `v` is a `bench-v2` payload: the schema, then the rules across fields, in order,
/// stopping at the first refusal.
pub fn validate(payload: &Value) -> Result<(), Refusal> {
    if !payload.is_object() {
        return refuse("not-object", "payload is not a JSON object");
    }
    if payload.get("v").is_none() {
        return refuse("missing-field", "v is missing");
    }
    if payload["v"] != VERSION {
        return refuse("version", format!("v must be {VERSION}"));
    }
    walk(schema(), payload, "")?;
    if payload["fps"].is_object() {
        check_fps(payload)?;
    }
    check_memory(payload)?;
    check_telemetry(payload)?;
    if !payload["run"].is_null() && payload["os"] != "macos" {
        return refuse("runner-os", "run is set but os is not macos");
    }
    Ok(())
}

/// The frame rates agree with each other and with the session.
fn check_fps(payload: &Value) -> Result<(), Refusal> {
    let fps = |key: &str| payload["fps"][key].as_f64().unwrap_or(0.0);
    let length = payload["len"].as_f64().unwrap_or(0.0);
    if fps("p1") > fps("p5") || fps("p5") > fps("med") {
        return refuse("lows-order", "fps.p1 <= fps.p5 <= fps.med does not hold");
    }
    let bands: Vec<f64> = payload["fps"]["bands"]
        .as_array()
        .map(|list| list.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let sum: f64 = bands.iter().sum();
    if !BANDS_SUM.contains(&sum) {
        return refuse("bands-sum", format!("fps.bands sum to {sum}"));
    }
    let (min, max) = avg_bounds(&bands);
    if fps("avg") < min - ROUNDING
        || fps("avg") > max + ROUNDING
        || fps("avg") < fps("p1") * AVG_OVER_P1_SLACK - ROUNDING
    {
        return refuse("avg-bounds", "fps.avg is outside what the bands allow");
    }
    if fps("t1") < fps("t0") || fps("t1") > length + 1.0 {
        return refuse("reading-window", "fps.t0 / fps.t1 do not fit the session");
    }
    if let Some(interval) = payload["fps"]["iv"].as_f64()
        && fps("n") > READINGS_FACTOR * (fps("t1") - fps("t0") + 1.0) / interval + READINGS_EXTRA
    {
        return refuse("reading-count", "fps.n is too high for the reading window");
    }
    Ok(())
}

/// The memory used fits the memory the machine has.
fn check_memory(payload: &Value) -> Result<(), Refusal> {
    if payload["mem"]["ram"]
        .as_f64()
        .is_some_and(|used| used > payload["ram"].as_f64().unwrap_or(0.0) + RAM_SLACK_GB)
    {
        return refuse(
            "mem-ram",
            format!("mem.ram is above ram + {RAM_SLACK_GB} GB"),
        );
    }
    if payload["mem"]["vram"]
        .as_f64()
        .is_some_and(|used| used > payload["vram"].as_f64().unwrap_or(0.0) + VRAM_SLACK_GB)
    {
        return refuse(
            "mem-vram",
            format!("mem.vram is above vram + {VRAM_SLACK_GB} GB"),
        );
    }
    Ok(())
}

/// The game's counts fit the readings and the session.
fn check_telemetry(payload: &Value) -> Result<(), Refusal> {
    let readings = payload["fps"]["n"].as_f64().unwrap_or(0.0);
    let length = payload["len"].as_f64().unwrap_or(0.0);
    if let Some(dips) = payload["tel"]["dips"].as_f64()
        && ((!payload["fps"].is_object() && dips > 0.0)
            || (payload["fps"].is_object() && dips > readings))
    {
        return refuse("tel-counts", "tel.dips does not fit the readings");
    }
    if payload["tel"]["ttff"]
        .as_f64()
        .is_some_and(|seconds| seconds > length + 1.0)
    {
        return refuse("tel-counts", "tel.ttff is after the end of the session");
    }
    Ok(())
}

/// The same for payload text, as sent.
pub fn validate_text(text: &str) -> Result<Value, Refusal> {
    if text.len() > MAX_BYTES {
        return refuse(
            "too-large",
            format!("payload is larger than {MAX_BYTES} bytes"),
        );
    }
    let value: Value =
        serde_json::from_str(text).or_else(|_| refuse("not-json", "payload is not valid JSON"))?;
    validate(&value)?;
    Ok(value)
}

/// One contribution per (account, channel, build, GPU model, launch configuration, OS, runner):
/// this is that key without the account. A newer contribution under the same key replaces the
/// older one.
pub fn contribution_key(payload: &Value) -> String {
    let config: Vec<&Value> = ["rt", "up", "fg", "preset", "scale", "ss", "msav"]
        .iter()
        .map(|key| &payload["cfg"][*key])
        .collect();
    [
        payload["ch"].as_str().unwrap_or_default().to_owned(),
        payload["b"].as_str().unwrap_or_default().to_owned(),
        gpu::model(payload["gpu"].as_str().unwrap_or_default()),
        payload["os"].as_str().unwrap_or_default().to_owned(),
        payload["run"].as_str().unwrap_or_default().to_owned(),
        serde_json::to_string(&config).unwrap_or_default(),
    ]
    .join("|")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn fixtures(kind: &str) -> Vec<(String, String)> {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/bench")
            .join(kind);
        let mut result: Vec<_> = std::fs::read_dir(directory)
            .unwrap()
            .map(|dir_entry| dir_entry.unwrap().path())
            .map(|path| {
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read_to_string(path).unwrap(),
                )
            })
            .collect();
        result.sort();
        result
    }

    #[test]
    fn the_shared_fixtures_are_accepted_and_refused_with_their_code() {
        for (name, text) in fixtures("valid") {
            assert_eq!(validate_text(&text).err(), None, "{name}");
        }
        let invalid = fixtures("invalid");
        assert!(invalid.len() > 40);
        for (name, text) in invalid {
            let code = name.split("--").next().unwrap();
            assert_eq!(
                validate_text(&text).err().map(|refusal| refusal.code),
                Some(code),
                "{name}"
            );
        }
    }

    #[test]
    fn the_key_ignores_the_session_and_keeps_the_setup() {
        let text = &fixtures("valid")
            .into_iter()
            .find(|(name, _)| name == "limits.json")
            .unwrap()
            .1;
        let mut payload: Value = serde_json::from_str(text).unwrap();
        let key = contribution_key(&payload);
        payload["len"] = 99.into();
        assert_eq!(contribution_key(&payload), key);
        payload["ch"] = "beta".into();
        assert_ne!(contribution_key(&payload), key);
    }
}
