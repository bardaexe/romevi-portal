// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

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
    if let Some(re) = cache.get(source) {
        return Some(re.clone());
    }
    let re = regex::Regex::new(source).ok()?;
    cache.insert(source.to_owned(), re.clone());
    Some(re)
}

fn type_matches(value: &Value, ty: &str) -> bool {
    match ty {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "integer" => {
            value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|x| x.fract() == 0.0)
        }
        "number" => value.is_number(),
        _ => false,
    }
}

/// The subset of JSON Schema the bench schema uses, walked in the schema's own key order.
fn walk(schema: &Value, value: &Value, path: &str) -> Result<(), Refusal> {
    let at = if path.is_empty() { "(root)" } else { path };
    check_value(schema, value, path, at)?;
    let num = |key: &str| schema.get(key).and_then(Value::as_f64);
    match value {
        Value::Null | Value::Bool(_) => Ok(()),
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if !x.is_finite()
                || num("minimum").is_some_and(|m| x < m)
                || num("exclusiveMinimum").is_some_and(|m| x <= m)
                || num("maximum").is_some_and(|m| x > m)
            {
                return refuse("range", format!("{at} is out of range"));
            }
            Ok(())
        }
        Value::String(s) => walk_string(schema, s, at),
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
    if let Some(ty) = schema.get("type") {
        let types: Vec<&str> = match ty {
            Value::String(t) => vec![t.as_str()],
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        if !types.iter().any(|t| type_matches(value, t)) {
            return refuse("type", format!("{at} must be {}", types.join(" or ")));
        }
    }
    Ok(())
}

fn walk_string(schema: &Value, s: &str, at: &str) -> Result<(), Refusal> {
    let num = |key: &str| schema.get(key).and_then(Value::as_f64);
    let length = s.chars().count() as f64;
    if num("minLength").is_some_and(|m| length < m) {
        return refuse("range", format!("{at} is too short"));
    }
    if num("maxLength").is_some_and(|m| length > m) {
        return refuse("range", format!("{at} is too long"));
    }
    if let Some(source) = schema.get("pattern").and_then(Value::as_str)
        && !pattern(source).is_some_and(|re| re.is_match(s))
    {
        return refuse("range", format!("{at} is not in the allowed form"));
    }
    Ok(())
}

fn walk_array(schema: &Value, items: &[Value], path: &str, at: &str) -> Result<(), Refusal> {
    let num = |key: &str| schema.get(key).and_then(Value::as_f64);
    let count = items.len() as f64;
    if num("minItems").is_some_and(|m| count < m) || num("maxItems").is_some_and(|m| count > m) {
        return refuse("range", format!("{at} has the wrong number of items"));
    }
    if let Some(item) = schema.get("items") {
        for (i, v) in items.iter().enumerate() {
            walk(item, v, &format!("{path}[{i}]"))?;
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
            .any(|k| !properties.is_some_and(|p| p.contains_key(k)))
    {
        return refuse(
            "unknown-field",
            format!("{at} has a field that bench-v2 does not define"),
        );
    }
    let mut walked = BTreeSet::new();
    let defined = properties
        .into_iter()
        .flat_map(|p| p.keys().map(String::as_str));
    for key in required.iter().copied().chain(defined) {
        if !walked.insert(key) {
            continue;
        }
        if let (Some(sub), Some(v)) = (properties.and_then(|p| p.get(key)), map.get(key)) {
            let inner = if path.is_empty() {
                key.to_owned()
            } else {
                format!("{path}.{key}")
            };
            walk(sub, v, &inner)?;
        }
    }
    Ok(())
}

/// The lowest and highest average the bands allow: each band's true share is within one point
/// of its shown percentage.
fn avg_bounds(bands: &[f64]) -> (f64, f64) {
    let lo: Vec<f64> = bands.iter().map(|r| ((r - 1.0) / 100.0).max(0.0)).collect();
    let hi: Vec<f64> = bands.iter().map(|r| ((r + 1.0) / 100.0).min(1.0)).collect();
    let extreme = |values: &[f64; 6], order: [usize; 6]| {
        let mut share = lo.clone();
        let mut left = 1.0 - share.iter().sum::<f64>();
        for i in order {
            let add = (hi[i] - share[i]).min(left.max(0.0));
            share[i] += add;
            left -= add;
        }
        share.iter().zip(values).map(|(s, v)| s * v).sum::<f64>()
    };
    (
        extreme(&BAND_FLOORS, [5, 4, 3, 2, 1, 0]),
        extreme(&BAND_CEILINGS, [0, 1, 2, 3, 4, 5]),
    )
}

/// Whether `v` is a `bench-v2` payload: the schema, then the rules across fields, in order,
/// stopping at the first refusal.
pub fn validate(v: &Value) -> Result<(), Refusal> {
    if !v.is_object() {
        return refuse("not-object", "payload is not a JSON object");
    }
    if v.get("v").is_none() {
        return refuse("missing-field", "v is missing");
    }
    if v["v"] != VERSION {
        return refuse("version", format!("v must be {VERSION}"));
    }
    walk(schema(), v, "")?;
    if v["fps"].is_object() {
        check_fps(v)?;
    }
    check_memory(v)?;
    check_telemetry(v)?;
    if !v["run"].is_null() && v["os"] != "macos" {
        return refuse("runner-os", "run is set but os is not macos");
    }
    Ok(())
}

/// The frame rates agree with each other and with the session.
fn check_fps(v: &Value) -> Result<(), Refusal> {
    let f = |k: &str| v["fps"][k].as_f64().unwrap_or(0.0);
    let len = v["len"].as_f64().unwrap_or(0.0);
    if f("p1") > f("p5") || f("p5") > f("med") {
        return refuse("lows-order", "fps.p1 <= fps.p5 <= fps.med does not hold");
    }
    let bands: Vec<f64> = v["fps"]["bands"]
        .as_array()
        .map(|b| b.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let sum: f64 = bands.iter().sum();
    if !(99.0..=101.0).contains(&sum) {
        return refuse("bands-sum", format!("fps.bands sum to {sum}"));
    }
    let (min, max) = avg_bounds(&bands);
    if f("avg") < min - ROUNDING
        || f("avg") > max + ROUNDING
        || f("avg") < f("p1") * 0.99 - ROUNDING
    {
        return refuse("avg-bounds", "fps.avg is outside what the bands allow");
    }
    if f("t1") < f("t0") || f("t1") > len + 1.0 {
        return refuse("reading-window", "fps.t0 / fps.t1 do not fit the session");
    }
    if let Some(iv) = v["fps"]["iv"].as_f64()
        && f("n") > 2.0 * (f("t1") - f("t0") + 1.0) / iv + 2.0
    {
        return refuse("reading-count", "fps.n is too high for the reading window");
    }
    Ok(())
}

/// The memory used fits the memory the machine has.
fn check_memory(v: &Value) -> Result<(), Refusal> {
    if v["mem"]["ram"]
        .as_f64()
        .is_some_and(|r| r > v["ram"].as_f64().unwrap_or(0.0) + 8.0)
    {
        return refuse("mem-ram", "mem.ram is above ram + 8 GB");
    }
    if v["mem"]["vram"]
        .as_f64()
        .is_some_and(|r| r > v["vram"].as_f64().unwrap_or(0.0) + 0.5)
    {
        return refuse("mem-vram", "mem.vram is above vram + 0.5 GB");
    }
    Ok(())
}

/// The game's counts fit the readings and the session.
fn check_telemetry(v: &Value) -> Result<(), Refusal> {
    let n = v["fps"]["n"].as_f64().unwrap_or(0.0);
    let len = v["len"].as_f64().unwrap_or(0.0);
    if let Some(dips) = v["tel"]["dips"].as_f64()
        && ((!v["fps"].is_object() && dips > 0.0) || (v["fps"].is_object() && dips > n))
    {
        return refuse("tel-counts", "tel.dips does not fit the readings");
    }
    if v["tel"]["ttff"].as_f64().is_some_and(|t| t > len + 1.0) {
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
    let cfg: Vec<&Value> = ["rt", "up", "fg", "preset", "scale", "ss", "msav"]
        .iter()
        .map(|k| &payload["cfg"][*k])
        .collect();
    [
        payload["ch"].as_str().unwrap_or_default().to_owned(),
        payload["b"].as_str().unwrap_or_default().to_owned(),
        gpu::model(payload["gpu"].as_str().unwrap_or_default()),
        payload["os"].as_str().unwrap_or_default().to_owned(),
        payload["run"].as_str().unwrap_or_default().to_owned(),
        serde_json::to_string(&cfg).unwrap_or_default(),
    ]
    .join("|")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn fixtures(kind: &str) -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/bench")
            .join(kind);
        let mut out: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| {
                (
                    p.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read_to_string(p).unwrap(),
                )
            })
            .collect();
        out.sort();
        out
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
                validate_text(&text).err().map(|r| r.code),
                Some(code),
                "{name}"
            );
        }
    }

    #[test]
    fn the_key_ignores_the_session_and_keeps_the_setup() {
        let text = &fixtures("valid")
            .into_iter()
            .find(|(n, _)| n == "limits.json")
            .unwrap()
            .1;
        let mut a: Value = serde_json::from_str(text).unwrap();
        let key = contribution_key(&a);
        a["len"] = 99.into();
        assert_eq!(contribution_key(&a), key);
        a["ch"] = "beta".into();
        assert_ne!(contribution_key(&a), key);
    }
}
