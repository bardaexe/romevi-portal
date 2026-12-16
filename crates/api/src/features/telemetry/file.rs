// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Telemetry files: Parquet, zstd-compressed, one row per record, every kind in one table (the
//! columns a kind does not use are null). Read them with DuckDB, ClickHouse or anything else
//! that reads Parquet; `docs/telemetry.md` lists the columns.

use std::sync::Arc;

use anyhow::Context;
use parquet::basic::{Compression, ZstdLevel};
use parquet::data_type::{
    BoolType, ByteArray, ByteArrayType, DataType, FloatType, Int32Type, Int64Type,
};
use parquet::file::metadata::KeyValue;
use parquet::file::properties::WriterProperties;
use parquet::file::writer::{SerializedFileWriter, SerializedRowGroupWriter};
use parquet::schema::parser::parse_message_type;
use uuid::Uuid;

use super::wire::{Batch, EntityKind, Record};

/// The columns, in the order [`write`] fills them.
pub const SCHEMA: &str = "
message romevi_telemetry_v1 {
  required binary account (STRING);
  required binary server (STRING);
  required binary session (STRING);
  required int64 batch_seq;
  required int64 client_build;
  required int64 received_at (TIMESTAMP(MILLIS,true));
  required int64 time (TIMESTAMP(MILLIS,true));
  required int64 session_ms;
  required binary kind (STRING);
  optional float x;
  optional float y;
  optional float z;
  optional float heading;
  optional int32 action;
  optional int32 decision;
  optional int64 weapon;
  optional binary entity_kind (STRING);
  optional int64 entity;
  optional binary entity_account (STRING);
  optional int32 arg;
  optional float origin_x;
  optional float origin_y;
  optional float origin_z;
  optional float dir_x;
  optional float dir_y;
  optional float dir_z;
  optional int64 bone;
  optional float distance;
  optional binary side (STRING);
  optional float amount;
  optional float health_after;
  optional boolean fatal;
  optional float value;
  optional int64 code;
}
";

/// One batch as received: when, and what.
pub struct Received<'a> {
    pub received_ms: i64,
    pub batch: &'a Batch,
}

/// The fields of one row that are not the batch's own.
#[derive(Default)]
struct Row {
    batch: usize,
    kind: &'static str,
    t: u32,
    x: Option<f32>,
    y: Option<f32>,
    z: Option<f32>,
    heading: Option<f32>,
    action: Option<i32>,
    decision: Option<i32>,
    weapon: Option<i64>,
    entity_kind: Option<&'static str>,
    entity: Option<i64>,
    entity_account: Option<Uuid>,
    arg: Option<i32>,
    origin: Option<[f32; 3]>,
    dir: Option<[f32; 3]>,
    bone: Option<i64>,
    distance: Option<f32>,
    side: Option<&'static str>,
    amount: Option<f32>,
    health_after: Option<f32>,
    fatal: Option<bool>,
    value: Option<f32>,
    code: Option<i64>,
}

fn row(index: usize, batch: &Batch, record: &Record) -> Row {
    let mut r = Row {
        batch: index,
        kind: record.kind(),
        t: record.t(),
        ..Row::default()
    };
    let entity = |r: &mut Row, kind: EntityKind, id: u32| {
        r.entity_kind = kind.name();
        if kind != EntityKind::None {
            r.entity = Some(i64::from(id));
        }
        if kind == EntityKind::Player {
            r.entity_account = batch.account_of(id);
        }
    };
    let weapon = |w: u32| (w != 0).then_some(i64::from(w));
    match *record {
        Record::Position {
            x, y, z, heading, ..
        } => {
            (r.x, r.y, r.z, r.heading) = (Some(x), Some(y), Some(z), Some(heading));
        }
        Record::Action {
            action,
            weapon: w,
            entity_kind,
            entity: id,
            arg,
            ..
        } => {
            r.action = Some(i32::from(action));
            r.weapon = weapon(w);
            entity(&mut r, entity_kind, id);
            r.arg = Some(arg);
        }
        Record::Shot {
            weapon: w,
            origin,
            direction,
            ..
        } => {
            r.weapon = weapon(w);
            r.origin = Some(origin);
            r.dir = Some(direction);
        }
        Record::Hit {
            entity_kind,
            entity: id,
            weapon: w,
            bone,
            distance,
            ..
        } => {
            entity(&mut r, entity_kind, id);
            r.weapon = weapon(w);
            r.bone = Some(i64::from(bone));
            r.distance = Some(distance);
        }
        Record::Damage {
            given,
            entity_kind,
            entity: id,
            weapon: w,
            bone,
            amount,
            health_after,
            fatal,
            ..
        } => {
            r.side = Some(if given { "given" } else { "taken" });
            entity(&mut r, entity_kind, id);
            r.weapon = weapon(w);
            r.bone = Some(i64::from(bone));
            r.amount = Some(amount);
            r.health_after = (health_after >= 0.0).then_some(health_after);
            r.fatal = Some(fatal);
        }
        Record::Death {
            entity_kind,
            entity: id,
            weapon: w,
            bone,
            ..
        } => {
            entity(&mut r, entity_kind, id);
            r.weapon = weapon(w);
            r.bone = Some(i64::from(bone));
        }
        Record::Decision {
            decision,
            entity_kind,
            entity: id,
            weapon: w,
            value,
            code,
            ..
        } => {
            r.decision = Some(i32::from(decision));
            entity(&mut r, entity_kind, id);
            r.weapon = weapon(w);
            r.value = Some(value);
            r.code = Some(i64::from(code));
        }
    }
    r
}

/// Writes one column; `values` must have one entry per row (`None` only in optional columns).
fn column<T: DataType>(
    group: &mut Group<'_>,
    required: bool,
    values: impl Iterator<Item = Option<T::T>>,
) -> anyhow::Result<()> {
    let mut writer = group
        .next_column()?
        .context("the schema has fewer columns than written")?;
    let mut present = Vec::new();
    let mut levels = Vec::new();
    for v in values {
        match v {
            Some(v) => {
                present.push(v);
                levels.push(1);
            }
            None => levels.push(0),
        }
    }
    if required {
        anyhow::ensure!(present.len() == levels.len(), "a required column has nulls");
        writer.typed::<T>().write_batch(&present, None, None)?;
    } else {
        writer
            .typed::<T>()
            .write_batch(&present, Some(&levels), None)?;
    }
    writer.close()?;
    Ok(())
}

fn text(s: &str) -> ByteArray {
    ByteArray::from(s.as_bytes().to_vec())
}

type Group<'a> = SerializedRowGroupWriter<'a, Vec<u8>>;

/// The columns every row takes from its batch: who, where, which batch, and when.
fn batch_columns(
    g: &mut Group<'_>,
    account: Uuid,
    batches: &[Received<'_>],
    rows: &[Row],
) -> anyhow::Result<()> {
    let head = |r: &Row| &batches[r.batch];
    let account = account.to_string();
    let servers: Vec<String> = batches
        .iter()
        .map(|b| b.batch.header.server.to_string())
        .collect();
    let sessions: Vec<String> = batches
        .iter()
        .map(|b| b.batch.header.session.to_string())
        .collect();
    let rs = || rows.iter();
    column::<ByteArrayType>(g, true, rs().map(|_| Some(text(&account))))?;
    column::<ByteArrayType>(g, true, rs().map(|r| Some(text(&servers[r.batch]))))?;
    column::<ByteArrayType>(g, true, rs().map(|r| Some(text(&sessions[r.batch]))))?;
    column::<Int64Type>(
        g,
        true,
        rs().map(|r| Some(i64::from(head(r).batch.header.seq))),
    )?;
    column::<Int64Type>(
        g,
        true,
        rs().map(|r| Some(i64::from(head(r).batch.header.client_build))),
    )?;
    column::<Int64Type>(g, true, rs().map(|r| Some(head(r).received_ms)))?;
    column::<Int64Type>(
        g,
        true,
        rs().map(|r| {
            let base = head(r).batch.header.base_unix_ms;
            Some(i64::try_from(base).unwrap_or(i64::MAX) + i64::from(r.t))
        }),
    )?;
    column::<Int64Type>(
        g,
        true,
        rs().map(|r| {
            let base = head(r).batch.header.base_session_ms;
            Some(i64::try_from(base).unwrap_or(i64::MAX - u32::MAX as i64) + i64::from(r.t))
        }),
    )
}

/// The record's own columns, in the schema's order.
fn record_columns(g: &mut Group<'_>, rows: &[Row]) -> anyhow::Result<()> {
    let rs = || rows.iter();
    column::<ByteArrayType>(g, true, rs().map(|r| Some(text(r.kind))))?;
    column::<FloatType>(g, false, rs().map(|r| r.x))?;
    column::<FloatType>(g, false, rs().map(|r| r.y))?;
    column::<FloatType>(g, false, rs().map(|r| r.z))?;
    column::<FloatType>(g, false, rs().map(|r| r.heading))?;
    column::<Int32Type>(g, false, rs().map(|r| r.action))?;
    column::<Int32Type>(g, false, rs().map(|r| r.decision))?;
    column::<Int64Type>(g, false, rs().map(|r| r.weapon))?;
    column::<ByteArrayType>(g, false, rs().map(|r| r.entity_kind.map(text)))?;
    column::<Int64Type>(g, false, rs().map(|r| r.entity))?;
    column::<ByteArrayType>(
        g,
        false,
        rs().map(|r| r.entity_account.map(|a| text(&a.to_string()))),
    )?;
    column::<Int32Type>(g, false, rs().map(|r| r.arg))?;
    for i in 0..3 {
        column::<FloatType>(g, false, rs().map(|r| r.origin.map(|o| o[i])))?;
    }
    for i in 0..3 {
        column::<FloatType>(g, false, rs().map(|r| r.dir.map(|d| d[i])))?;
    }
    column::<Int64Type>(g, false, rs().map(|r| r.bone))?;
    column::<FloatType>(g, false, rs().map(|r| r.distance))?;
    column::<ByteArrayType>(g, false, rs().map(|r| r.side.map(text)))?;
    column::<FloatType>(g, false, rs().map(|r| r.amount))?;
    column::<FloatType>(g, false, rs().map(|r| r.health_after))?;
    column::<BoolType>(g, false, rs().map(|r| r.fatal))?;
    column::<FloatType>(g, false, rs().map(|r| r.value))?;
    column::<Int64Type>(g, false, rs().map(|r| r.code))
}

/// One player's batches as a Parquet file.
pub fn write(account: Uuid, batches: &[Received<'_>]) -> anyhow::Result<Vec<u8>> {
    let schema = Arc::new(parse_message_type(SCHEMA)?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::try_new(3)?))
            .set_created_by("romevi-portal telemetry".into())
            .set_key_value_metadata(Some(vec![KeyValue::new(
                "romevi.telemetry.version".into(),
                "1".to_owned(),
            )]))
            .build(),
    );
    let mut writer = SerializedFileWriter::new(Vec::new(), schema, properties)?;
    let rows: Vec<Row> = batches
        .iter()
        .enumerate()
        .flat_map(|(i, b)| b.batch.records.iter().map(move |r| row(i, b.batch, r)))
        .collect();
    let mut g = writer.next_row_group()?;
    batch_columns(&mut g, account, batches, &rows)?;
    record_columns(&mut g, &rows)?;
    anyhow::ensure!(
        g.next_column()?.is_none(),
        "the schema has more columns than written"
    );
    g.close()?;
    Ok(writer.into_inner()?)
}
