// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The published aggregate, built from the stored contributions. Deterministic: the same
//! contributions and date give the same JSON.
//!
//! - **Rows**: channel → build → configuration (`rt`, `up`, `fg`, `run`, `os`; null is its own
//!   value) → GPU class. Nothing picks one configuration to represent a build.
//! - **GPU class**: the normalised model + " class". A model with fewer than `early` accounts in
//!   a build and configuration is shown under its tier instead; a model without a tier keeps its
//!   own row.
//! - **One vote per account**: within a row each account counts once (its most recent
//!   contribution), with equal weight.
//! - **Level**: `none` below 2 accounts (only `n` and `pcs` are published), `early` from 2,
//!   `full` from 5 accounts on at least 3 PCs (distinct GPU model, CPU and RAM).
//! - **Quantiles** interpolate between closest ranks (R type 7). Frame rates, GB, hours and
//!   seconds are rounded to 1 decimal; shares and rates to 2.
//! - No account ids or times are published, only the `generated` date.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use super::gpu;

pub const VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Threshold {
    pub early: usize,
    pub accounts: usize,
    pub pcs: usize,
}

pub const THRESHOLD: Threshold = Threshold {
    early: 2,
    accounts: 5,
    pcs: 3,
};

/// One stored contribution. `id` is a v7 UUID, so it orders contributions by when they came.
pub struct Record {
    pub id: Uuid,
    pub account: Uuid,
    pub payload: Value,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cfg {
    pub rt: Option<bool>,
    pub up: Option<String>,
    pub fg: Option<bool>,
    pub run: Option<String>,
    pub os: Option<String>,
}

impl Cfg {
    fn of(p: &Value) -> Self {
        let text = |v: &Value| v.as_str().map(str::to_owned);
        Self {
            rt: p["cfg"]["rt"].as_bool(),
            up: text(&p["cfg"]["up"]),
            fg: p["cfg"]["fg"].as_bool(),
            run: text(&p["run"]),
            os: text(&p["os"]),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Fps {
    pub med: f64,
    pub iqr: [f64; 2],
    pub p1: f64,
    pub n: usize,
}

#[derive(Debug, Serialize)]
pub struct Mem {
    pub ram_med: Option<f64>,
    pub ram_p90: Option<f64>,
    pub vram_med: Option<f64>,
    pub vram_p90: Option<f64>,
    pub vram_limit_share: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Tel {
    pub ttff_med: Option<f64>,
    pub pcache_hit_med: Option<f64>,
    pub prefused_share: Option<f64>,
    pub devrm_per_hour: Option<f64>,
    pub dips_per_hour_med: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Bucket {
    pub cfg: Cfg,
    pub gpu: String,
    pub n: usize,
    pub pcs: usize,
    pub level: &'static str,
    pub fps: Option<Fps>,
    pub hours: Option<f64>,
    pub crashes_per_hour: Option<f64>,
    pub mem: Option<Mem>,
    pub tel: Option<Tel>,
    pub kp: Option<BTreeMap<String, f64>>,
}

#[derive(Debug, Serialize)]
pub struct Build {
    /// The newest version the contributions name for this build; null when none did.
    pub version: Option<String>,
    pub buckets: Vec<Bucket>,
}

#[derive(Debug, Default, Serialize)]
pub struct Channel {
    pub builds: BTreeMap<String, Build>,
}

#[derive(Debug, Serialize)]
pub struct Aggregate {
    pub v: u32,
    pub generated: String,
    pub threshold: Threshold,
    pub tiers: BTreeMap<String, String>,
    pub channels: BTreeMap<String, Channel>,
}

/// Where a contribution counts: the row it is in and that row's level.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Placement {
    pub channel: String,
    pub build: String,
    pub gpu: String,
    pub n: usize,
    pub pcs: usize,
    pub level: &'static str,
}

fn r1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

/// Linear interpolation between closest ranks (R type 7, numpy's default).
pub fn quantile(values: &[f64], q: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let pos = (sorted.len() - 1) as f64 * q;
    let (lo, hi) = (pos.floor() as usize, pos.ceil() as usize);
    Some(sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f64))
}

fn median(values: &[f64]) -> Option<f64> {
    quantile(values, 0.5)
}

fn share(hits: usize, total: usize) -> Option<f64> {
    (total > 0).then(|| hits as f64 / total as f64)
}

pub fn level(n: usize, pcs: usize) -> &'static str {
    if n < THRESHOLD.early {
        "none"
    } else if n >= THRESHOLD.accounts && pcs >= THRESHOLD.pcs {
        "full"
    } else {
        "early"
    }
}

fn numbers(list: &[&Value], read: impl Fn(&Value) -> Option<f64>) -> Vec<f64> {
    list.iter().filter_map(|p| read(p)).collect()
}

/// A contribution's length in seconds.
fn len(p: &Value) -> f64 {
    p["len"].as_f64().unwrap_or(0.0)
}

/// The median frame rate with its spread and the median 1 % low, over the contributions that
/// measured them.
fn fps(payloads: &[&Value]) -> Option<Fps> {
    let with_fps: Vec<&&Value> = payloads.iter().filter(|p| p["fps"].is_object()).collect();
    if with_fps.is_empty() {
        return None;
    }
    let read = |key: &str| -> Vec<f64> {
        with_fps
            .iter()
            .filter_map(|p| p["fps"][key].as_f64())
            .collect()
    };
    let (meds, lows) = (read("med"), read("p1"));
    Some(Fps {
        med: r1(median(&meds).unwrap_or(0.0)),
        iqr: [
            r1(quantile(&meds, 0.25).unwrap_or(0.0)),
            r1(quantile(&meds, 0.75).unwrap_or(0.0)),
        ],
        p1: r1(median(&lows).unwrap_or(0.0)),
        n: with_fps.len(),
    })
}

/// Memory use; None when no contribution measured any.
fn mem(payloads: &[&Value]) -> Option<Mem> {
    let ram = numbers(payloads, |p| p["mem"]["ram"].as_f64());
    let vram = numbers(payloads, |p| p["mem"]["vram"].as_f64());
    let vlim: Vec<bool> = payloads
        .iter()
        .filter_map(|p| p["mem"]["vlim"].as_bool())
        .collect();
    let mem = Mem {
        ram_med: median(&ram).map(r1),
        ram_p90: quantile(&ram, 0.9).map(r1),
        vram_med: median(&vram).map(r1),
        vram_p90: quantile(&vram, 0.9).map(r1),
        vram_limit_share: share(vlim.iter().filter(|v| **v).count(), vlim.len()).map(r2),
    };
    let empty = mem.ram_med.is_none()
        && mem.ram_p90.is_none()
        && mem.vram_med.is_none()
        && mem.vram_p90.is_none()
        && mem.vram_limit_share.is_none();
    (!empty).then_some(mem)
}

/// Device removals per hour, over the contributions that counted them.
fn devrm_per_hour(payloads: &[&Value]) -> Option<f64> {
    let devrm: Vec<&&Value> = payloads
        .iter()
        .filter(|p| p["tel"]["devrm"].is_number())
        .collect();
    let hours = devrm.iter().map(|p| len(p)).sum::<f64>() / 3600.0;
    (hours > 0.0).then(|| {
        r2(devrm
            .iter()
            .filter_map(|p| p["tel"]["devrm"].as_f64())
            .sum::<f64>()
            / hours)
    })
}

/// The game's own telemetry; None when no contribution carried any.
fn tel(payloads: &[&Value]) -> Option<Tel> {
    let hit_rates = numbers(payloads, |p| {
        let (made, loaded) = (p["tel"]["pmade"].as_f64()?, p["tel"]["ploaded"].as_f64()?);
        (made + loaded > 0.0).then(|| loaded / (made + loaded))
    });
    let refused = numbers(payloads, |p| p["tel"]["prefused"].as_f64());
    let dips = numbers(payloads, |p| {
        let (d, l) = (p["tel"]["dips"].as_f64()?, len(p));
        (l > 0.0).then(|| d / (l / 3600.0))
    });
    let tel = Tel {
        ttff_med: median(&numbers(payloads, |p| p["tel"]["ttff"].as_f64())).map(r1),
        pcache_hit_med: median(&hit_rates).map(r2),
        prefused_share: share(refused.iter().filter(|v| **v > 0.0).count(), refused.len()).map(r2),
        devrm_per_hour: devrm_per_hour(payloads),
        dips_per_hour_med: median(&dips).map(r2),
    };
    let empty = tel.ttff_med.is_none()
        && tel.pcache_hit_med.is_none()
        && tel.prefused_share.is_none()
        && tel.devrm_per_hour.is_none()
        && tel.dips_per_hour_med.is_none();
    (!empty).then_some(tel)
}

/// Each known problem's share of the contributions that reported it (once each).
fn known_problems(payloads: &[&Value]) -> BTreeMap<String, f64> {
    let mut kp: BTreeMap<String, usize> = BTreeMap::new();
    for p in payloads {
        let ids: BTreeSet<&str> = p["diag"]["kp"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for id in ids {
            *kp.entry(id.to_owned()).or_default() += 1;
        }
    }
    let total = payloads.len() as f64;
    kp.into_iter()
        .map(|(id, count)| (id, r2(count as f64 / total)))
        .collect()
}

/// A row's numbers; only `n` and `pcs` below the `early` level.
fn stats(cfg: Cfg, gpu: String, n: usize, pcs: usize, payloads: &[&Value]) -> Bucket {
    let lvl = level(n, pcs);
    let mut bucket = Bucket {
        cfg,
        gpu,
        n,
        pcs,
        level: lvl,
        fps: None,
        hours: None,
        crashes_per_hour: None,
        mem: None,
        tel: None,
        kp: None,
    };
    if lvl == "none" {
        return bucket;
    }
    let hours = payloads.iter().map(|p| len(p)).sum::<f64>() / 3600.0;
    let crashes = payloads.iter().filter(|p| p["exit"] == "crash").count();
    bucket.fps = fps(payloads);
    bucket.hours = Some(r1(hours));
    bucket.crashes_per_hour = (hours > 0.0).then(|| r2(crashes as f64 / hours));
    bucket.mem = mem(payloads);
    bucket.tel = tel(payloads);
    bucket.kp = Some(known_problems(payloads));
    bucket
}

/// channel → build → configuration → records.
type Tree<'a> = BTreeMap<&'a str, BTreeMap<&'a str, BTreeMap<Cfg, Vec<&'a Record>>>>;
/// (channel, build) → the newest record naming a version, and that version.
type Versions<'a> = BTreeMap<(&'a str, &'a str), (Uuid, String)>;

/// The records of `channels` in their rows, and each build's newest version.
fn sort<'a>(records: &'a [Record], channels: &[&str]) -> (Tree<'a>, Versions<'a>) {
    let mut tree: Tree<'a> = BTreeMap::new();
    let mut versions: Versions<'a> = BTreeMap::new();
    for r in records {
        let (Some(ch), Some(b)) = (r.payload["ch"].as_str(), r.payload["b"].as_str()) else {
            continue;
        };
        if !channels.contains(&ch) {
            continue;
        }
        tree.entry(ch)
            .or_default()
            .entry(b)
            .or_default()
            .entry(Cfg::of(&r.payload))
            .or_default()
            .push(r);
        if let Some(v) = r.payload["bv"].as_str() {
            let slot = versions.entry((ch, b)).or_insert((r.id, v.to_owned()));
            if slot.0 < r.id {
                *slot = (r.id, v.to_owned());
            }
        }
    }
    (tree, versions)
}

fn model(r: &Record) -> String {
    gpu::model(r.payload["gpu"].as_str().unwrap_or_default())
}

/// One configuration's records by GPU label: the model's class, or its tier while fewer than
/// `early` accounts have that model in the configuration.
fn by_gpu<'a>(
    group: &[&'a Record],
    tiers: &BTreeMap<String, String>,
) -> BTreeMap<String, Vec<&'a Record>> {
    let mut accounts: BTreeMap<String, BTreeSet<Uuid>> = BTreeMap::new();
    for r in group {
        accounts.entry(model(r)).or_default().insert(r.account);
    }
    let mut labelled: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in group {
        let m = model(r);
        let label = match tiers.get(&m) {
            Some(tier) if accounts[&m].len() < THRESHOLD.early => tier.clone(),
            _ => gpu::class(&m),
        };
        labelled.entry(label).or_default().push(r);
    }
    labelled
}

/// Every account once: its most recent contribution in the row, in the order they came.
fn latest<'a>(list: &[&'a Record]) -> Vec<&'a Record> {
    let mut latest: BTreeMap<Uuid, &Record> = BTreeMap::new();
    for r in list {
        if latest.get(&r.account).is_none_or(|old| old.id < r.id) {
            latest.insert(r.account, r);
        }
    }
    let mut chosen: Vec<&Record> = latest.into_values().collect();
    chosen.sort_by_key(|r| r.id);
    chosen
}

/// How many distinct PCs (GPU model, CPU and RAM) the contributions come from.
fn pcs(chosen: &[&Record]) -> usize {
    chosen
        .iter()
        .map(|r| {
            (
                model(r),
                r.payload["cpu"].to_string(),
                r.payload["ram"].to_string(),
            )
        })
        .collect::<BTreeSet<_>>()
        .len()
}

/// One configuration's rows, and where each of its records counts.
fn rows(
    (ch, b): (&str, &str),
    cfg: &Cfg,
    group: &[&Record],
    tiers: &BTreeMap<String, String>,
    placement: &mut BTreeMap<Uuid, Placement>,
) -> Vec<Bucket> {
    let mut buckets = Vec::new();
    for (gpu_label, list) in by_gpu(group, tiers) {
        let chosen = latest(&list);
        let (n, pcs) = (chosen.len(), pcs(&chosen));
        let payloads: Vec<&Value> = chosen.iter().map(|r| &r.payload).collect();
        let bucket = stats(cfg.clone(), gpu_label.clone(), n, pcs, &payloads);
        for r in &list {
            let place = Placement {
                channel: ch.to_owned(),
                build: b.to_owned(),
                gpu: gpu_label.clone(),
                n,
                pcs,
                level: bucket.level,
            };
            placement.insert(r.id, place);
        }
        buckets.push(bucket);
    }
    buckets
}

/// The aggregate of `records` (in any order), with `channels` only, and where each record counts.
pub fn build(
    records: &[Record],
    channels: &[&str],
    generated: String,
) -> (Aggregate, BTreeMap<Uuid, Placement>) {
    let tiers = gpu::tiers();
    let (tree, mut versions) = sort(records, channels);
    let mut placement = BTreeMap::new();
    let mut out = BTreeMap::new();
    for (ch, builds) in tree {
        let mut channel = Channel::default();
        for (b, cfgs) in builds {
            let mut buckets: Vec<Bucket> = Vec::new();
            for (cfg, group) in &cfgs {
                buckets.extend(rows((ch, b), cfg, group, tiers, &mut placement));
            }
            buckets.sort_by(|x, y| (&x.cfg, &x.gpu).cmp(&(&y.cfg, &y.gpu)));
            let version = versions.remove(&(ch, b)).map(|(_, v)| v);
            channel
                .builds
                .insert(b.to_owned(), Build { version, buckets });
        }
        out.insert(ch.to_owned(), channel);
    }
    let aggregate = Aggregate {
        v: VERSION,
        generated,
        threshold: THRESHOLD,
        tiers: tiers.clone(),
        channels: out,
    };
    (aggregate, placement)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn payload(gpu: &str, cpu: &str, med: f64) -> Value {
        json!({
            "v": 2, "ch": "release", "b": format!("zip:{}", "ab".repeat(32)), "bv": "0.1.16", "os": "windows", "run": null,
            "gpu": gpu, "cpu": cpu, "ram": 32,
            "cfg": { "rt": false, "up": "dlss-q", "fg": false },
            "fps": { "med": med, "p1": med / 2.0 }, "len": 3600, "exit": "ok",
            "mem": { "ram": 10.0, "vram": 7.0, "vlim": false },
            "tel": { "ttff": 20.0, "pmade": 10, "ploaded": 90, "prefused": 0, "devrm": 0, "dips": 2 },
            "diag": { "kp": ["shader-stutter"] }
        })
    }

    fn record(account: u128, payload: Value) -> Record {
        Record {
            id: Uuid::now_v7(),
            account: Uuid::from_u128(account),
            payload,
        }
    }

    #[test]
    fn quantiles_interpolate_like_numpy() {
        assert_eq!(quantile(&[1.0, 2.0, 3.0, 4.0], 0.25), Some(1.75));
        assert_eq!(quantile(&[5.0], 0.9), Some(5.0));
        assert_eq!(quantile(&[], 0.5), None);
    }

    #[test]
    fn rows_count_each_account_once_and_publish_nothing_below_two() {
        let one = vec![record(1, payload("NVIDIA GeForce RTX 4070", "a", 60.0))];
        let (agg, _) = build(&one, &["release"], "2026-12-11".into());
        let bucket = &agg.channels["release"]
            .builds
            .values()
            .next()
            .unwrap()
            .buckets[0];
        assert_eq!(
            (bucket.n, bucket.level, bucket.fps.is_none()),
            (1, "none", true)
        );

        let records = vec![
            record(1, payload("NVIDIA GeForce RTX 4070", "a", 50.0)),
            record(1, payload("NVIDIA GeForce RTX 4070", "a", 60.0)),
            record(2, payload("NVIDIA GeForce RTX 4070", "b", 70.0)),
        ];
        let (agg, placement) = build(&records, &["release"], "2026-12-11".into());
        let build = agg.channels["release"].builds.values().next().unwrap();
        assert_eq!(build.version.as_deref(), Some("0.1.16"));
        let bucket = &build.buckets[0];
        assert_eq!(
            (bucket.gpu.as_str(), bucket.n, bucket.pcs, bucket.level),
            ("RTX 4070 class", 2, 2, "early")
        );
        // The newer of account 1's two contributions counts: median of 60 and 70.
        assert_eq!(bucket.fps.as_ref().unwrap().med, 65.0);
        assert_eq!(bucket.kp.as_ref().unwrap()["shader-stutter"], 1.0);
        assert_eq!(placement.len(), 3);
    }

    #[test]
    fn a_lone_model_with_a_tier_is_shown_under_it_and_unlisted_channels_are_left_out() {
        let mut dev = payload("NVIDIA GeForce GTX 1650", "a", 30.0);
        dev["ch"] = "dev".into();
        let records = vec![
            record(1, payload("NVIDIA GeForce GTX 1650", "a", 30.0)),
            record(2, dev),
        ];
        let (agg, _) = build(&records, &["release", "beta", "alpha"], "2026-12-11".into());
        assert!(!agg.channels.contains_key("dev"));
        let bucket = &agg.channels["release"]
            .builds
            .values()
            .next()
            .unwrap()
            .buckets[0];
        assert_eq!(bucket.gpu, "GTX 1650 / RX 6400 tier");
    }
}
