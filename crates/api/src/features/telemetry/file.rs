// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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

/// The zstd level files are written at: zstd's own default, fast with a good ratio.
const ZSTD_LEVEL: i32 = 3;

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
    let mut row = Row {
        batch: index,
        kind: record.kind(),
        t: record.t(),
        ..Row::default()
    };
    let entity = |row: &mut Row, kind: EntityKind, id: u32| {
        row.entity_kind = kind.name();
        if kind != EntityKind::None {
            row.entity = Some(i64::from(id));
        }
        if kind == EntityKind::Player {
            row.entity_account = batch.account_of(id);
        }
    };
    let weapon = |hash: u32| (hash != 0).then_some(i64::from(hash));
    match *record {
        Record::Position {
            x, y, z, heading, ..
        } => {
            (row.x, row.y, row.z, row.heading) = (Some(x), Some(y), Some(z), Some(heading));
        }
        Record::Action {
            action,
            weapon: weapon_hash,
            entity_kind,
            entity: id,
            arg,
            ..
        } => {
            row.action = Some(i32::from(action));
            row.weapon = weapon(weapon_hash);
            entity(&mut row, entity_kind, id);
            row.arg = Some(arg);
        }
        Record::Shot {
            weapon: weapon_hash,
            origin,
            direction,
            ..
        } => {
            row.weapon = weapon(weapon_hash);
            row.origin = Some(origin);
            row.dir = Some(direction);
        }
        Record::Hit {
            entity_kind,
            entity: id,
            weapon: weapon_hash,
            bone,
            distance,
            ..
        } => {
            entity(&mut row, entity_kind, id);
            row.weapon = weapon(weapon_hash);
            row.bone = Some(i64::from(bone));
            row.distance = Some(distance);
        }
        Record::Damage {
            given,
            entity_kind,
            entity: id,
            weapon: weapon_hash,
            bone,
            amount,
            health_after,
            fatal,
            ..
        } => {
            row.side = Some(if given { "given" } else { "taken" });
            entity(&mut row, entity_kind, id);
            row.weapon = weapon(weapon_hash);
            row.bone = Some(i64::from(bone));
            row.amount = Some(amount);
            row.health_after = (health_after >= 0.0).then_some(health_after);
            row.fatal = Some(fatal);
        }
        Record::Death {
            entity_kind,
            entity: id,
            weapon: weapon_hash,
            bone,
            ..
        } => {
            entity(&mut row, entity_kind, id);
            row.weapon = weapon(weapon_hash);
            row.bone = Some(i64::from(bone));
        }
        Record::Decision {
            decision,
            entity_kind,
            entity: id,
            weapon: weapon_hash,
            value,
            code,
            ..
        } => {
            row.decision = Some(i32::from(decision));
            entity(&mut row, entity_kind, id);
            row.weapon = weapon(weapon_hash);
            row.value = Some(value);
            row.code = Some(i64::from(code));
        }
    }
    row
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
    for value in values {
        match value {
            Some(value) => {
                present.push(value);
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

fn text(value: &str) -> ByteArray {
    ByteArray::from(value.as_bytes().to_vec())
}

type Group<'a> = SerializedRowGroupWriter<'a, Vec<u8>>;

/// The columns every row takes from its batch: who, where, which batch, and when.
fn batch_columns(
    group: &mut Group<'_>,
    account: Uuid,
    batches: &[Received<'_>],
    rows: &[Row],
) -> anyhow::Result<()> {
    let head = |row: &Row| &batches[row.batch];
    let account = account.to_string();
    let servers: Vec<String> = batches
        .iter()
        .map(|received| received.batch.header.server.to_string())
        .collect();
    let sessions: Vec<String> = batches
        .iter()
        .map(|received| received.batch.header.session.to_string())
        .collect();
    let rows_iter = || rows.iter();
    column::<ByteArrayType>(group, true, rows_iter().map(|_| Some(text(&account))))?;
    column::<ByteArrayType>(
        group,
        true,
        rows_iter().map(|row| Some(text(&servers[row.batch]))),
    )?;
    column::<ByteArrayType>(
        group,
        true,
        rows_iter().map(|row| Some(text(&sessions[row.batch]))),
    )?;
    column::<Int64Type>(
        group,
        true,
        rows_iter().map(|row| Some(i64::from(head(row).batch.header.seq))),
    )?;
    column::<Int64Type>(
        group,
        true,
        rows_iter().map(|row| Some(i64::from(head(row).batch.header.client_build))),
    )?;
    column::<Int64Type>(
        group,
        true,
        rows_iter().map(|row| Some(head(row).received_ms)),
    )?;
    time_columns(group, batches, rows)
}

/// When each row happened: as Unix time, and as time into the player's session.
fn time_columns(
    group: &mut Group<'_>,
    batches: &[Received<'_>],
    rows: &[Row],
) -> anyhow::Result<()> {
    let head = |row: &Row| &batches[row.batch];
    let rows_iter = || rows.iter();
    column::<Int64Type>(
        group,
        true,
        rows_iter().map(|row| {
            let base = head(row).batch.header.base_unix_ms;
            Some(i64::try_from(base).unwrap_or(i64::MAX) + i64::from(row.t))
        }),
    )?;
    column::<Int64Type>(
        group,
        true,
        rows_iter().map(|row| {
            let base = head(row).batch.header.base_session_ms;
            Some(i64::try_from(base).unwrap_or(i64::MAX - u32::MAX as i64) + i64::from(row.t))
        }),
    )
}

/// The record's own columns, in the schema's order.
fn record_columns(group: &mut Group<'_>, rows: &[Row]) -> anyhow::Result<()> {
    let rows_iter = || rows.iter();
    column::<ByteArrayType>(group, true, rows_iter().map(|row| Some(text(row.kind))))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.x))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.y))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.z))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.heading))?;
    column::<Int32Type>(group, false, rows_iter().map(|row| row.action))?;
    column::<Int32Type>(group, false, rows_iter().map(|row| row.decision))?;
    column::<Int64Type>(group, false, rows_iter().map(|row| row.weapon))?;
    column::<ByteArrayType>(
        group,
        false,
        rows_iter().map(|row| row.entity_kind.map(text)),
    )?;
    column::<Int64Type>(group, false, rows_iter().map(|row| row.entity))?;
    column::<ByteArrayType>(
        group,
        false,
        rows_iter().map(|row| row.entity_account.map(|account| text(&account.to_string()))),
    )?;
    column::<Int32Type>(group, false, rows_iter().map(|row| row.arg))?;
    for i in 0..3 {
        column::<FloatType>(
            group,
            false,
            rows_iter().map(|row| row.origin.map(|origin| origin[i])),
        )?;
    }
    for i in 0..3 {
        column::<FloatType>(
            group,
            false,
            rows_iter().map(|row| row.dir.map(|direction| direction[i])),
        )?;
    }
    column::<Int64Type>(group, false, rows_iter().map(|row| row.bone))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.distance))?;
    column::<ByteArrayType>(group, false, rows_iter().map(|row| row.side.map(text)))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.amount))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.health_after))?;
    column::<BoolType>(group, false, rows_iter().map(|row| row.fatal))?;
    column::<FloatType>(group, false, rows_iter().map(|row| row.value))?;
    column::<Int64Type>(group, false, rows_iter().map(|row| row.code))
}

/// One player's batches as a Parquet file.
pub fn write(account: Uuid, batches: &[Received<'_>]) -> anyhow::Result<Vec<u8>> {
    let schema = Arc::new(parse_message_type(SCHEMA)?);
    let properties = Arc::new(
        WriterProperties::builder()
            .set_compression(Compression::ZSTD(ZstdLevel::try_new(ZSTD_LEVEL)?))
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
        .flat_map(|(i, received)| {
            received
                .batch
                .records
                .iter()
                .map(move |record| row(i, received.batch, record))
        })
        .collect();
    let mut group = writer.next_row_group()?;
    batch_columns(&mut group, account, batches, &rows)?;
    record_columns(&mut group, &rows)?;
    anyhow::ensure!(
        group.next_column()?.is_none(),
        "the schema has more columns than written"
    );
    group.close()?;
    Ok(writer.into_inner()?)
}
