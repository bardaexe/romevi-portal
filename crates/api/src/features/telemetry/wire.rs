// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The telemetry batch as the game sends it: version 1. `docs/telemetry.md` is the reference;
//! this module and that page change together.
//!
//! The request body is one zstd frame. Decompressed, it is little-endian throughout:
//!
//! ```text
//! header (72 bytes)
//!   0  magic          "RVTM"
//!   4  version        u8 = 1
//!   5  flags          u8 = 0
//!   6  reserved       u16 = 0
//!   8  server         16 bytes: the server's portal id (a UUID, RFC 4122 byte order)
//!  24  session        16 bytes: a random UUID the game makes when it joins
//!  40  seq            u32: this batch's number in the session, from 0
//!  44  client_build   u32: the game client's version X.Y.Z as X * 100 000 000 + Y * 100 000 + Z
//!                      (0.1.32 is 100 032; 0 if unknown)
//!  48  base_unix_ms   u64: the game's wall clock at offset 0, Unix milliseconds
//!  56  base_session_ms u64: the session's clock at offset 0, milliseconds since the join
//!  64  record_count   u32
//!  68  player_count   u16
//!  70  reserved       u16 = 0
//! players: player_count × (player u32, account 16 bytes)
//! records: record_count × (kind u8, then the kind's fields; each starts with t u32, the offset
//!          in milliseconds from the batch's base)
//! ```

use uuid::Uuid;

pub const MAGIC: [u8; 4] = *b"RVTM";
pub const VERSION: u8 = 1;
pub const HEADER_LEN: usize = 72;
/// Records in one batch, at most.
pub const MAX_RECORDS: usize = 100_000;
/// Players named in one batch, at most.
pub const MAX_PLAYERS: usize = 256;
/// A record's offset from the batch's base, at most (ten minutes).
pub const MAX_OFFSET_MS: u32 = 600_000;
/// A coordinate's magnitude, at most (metres; the map is far smaller).
pub const MAX_COORD: f32 = 100_000.0;
/// The bytes of the shortest record.
const SHORTEST_RECORD: usize = 18;
/// The bytes of one named player: player id u32, then account UUID.
const PLAYER_ENTRY: usize = 4 + 16;
/// What a batch costs in memory besides its records and players, about.
const BATCH_OVERHEAD: usize = 256;
/// How far a direction's length may be from 1.
const UNIT_TOLERANCE: f32 = 0.01;
/// The longest hit distance, in metres.
const MAX_DISTANCE: f32 = 10_000.0;

/// What a record names: nothing, a player (by the server's player id), or a game entity (by
/// the server's entity id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    None = 0,
    Player = 1,
    Ped = 2,
    Vehicle = 3,
    Object = 4,
}

impl EntityKind {
    fn from_u8(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::None,
            1 => Self::Player,
            2 => Self::Ped,
            3 => Self::Vehicle,
            4 => Self::Object,
            _ => return None,
        })
    }

    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Player => Some("player"),
            Self::Ped => Some("ped"),
            Self::Vehicle => Some("vehicle"),
            Self::Object => Some("object"),
        }
    }
}

/// One thing that happened, `t` milliseconds after the batch's base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Record {
    /// Kind 1: where the player is, 10 times a second (x, y, z, heading: a vector4).
    Position {
        t: u32,
        x: f32,
        y: f32,
        z: f32,
        heading: f32,
    },
    /// Kind 2: something the player did (`action`: see docs/telemetry.md).
    Action {
        t: u32,
        action: u16,
        weapon: u32,
        entity_kind: EntityKind,
        entity: u32,
        arg: i32,
    },
    /// Kind 3: a shot's ray.
    Shot {
        t: u32,
        weapon: u32,
        origin: [f32; 3],
        direction: [f32; 3],
    },
    /// Kind 4: the player's shot or blow hit an entity.
    Hit {
        t: u32,
        entity_kind: EntityKind,
        entity: u32,
        weapon: u32,
        bone: u32,
        distance: f32,
    },
    /// Kind 5: damage the player took (`given` false) or gave.
    Damage {
        t: u32,
        given: bool,
        entity_kind: EntityKind,
        entity: u32,
        weapon: u32,
        bone: u32,
        amount: f32,
        health_after: f32,
        fatal: bool,
    },
    /// Kind 6: the player died.
    Death {
        t: u32,
        entity_kind: EntityKind,
        entity: u32,
        weapon: u32,
        bone: u32,
    },
    /// Kind 7: what the server ordered, as the game received it (`decision`: see the docs).
    Decision {
        t: u32,
        decision: u16,
        entity_kind: EntityKind,
        entity: u32,
        weapon: u32,
        value: f32,
        code: u32,
    },
}

impl Record {
    pub fn t(&self) -> u32 {
        match *self {
            Self::Position { t, .. }
            | Self::Action { t, .. }
            | Self::Shot { t, .. }
            | Self::Hit { t, .. }
            | Self::Damage { t, .. }
            | Self::Death { t, .. }
            | Self::Decision { t, .. } => t,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Position { .. } => "position",
            Self::Action { .. } => "action",
            Self::Shot { .. } => "shot",
            Self::Hit { .. } => "hit",
            Self::Damage { .. } => "damage",
            Self::Death { .. } => "death",
            Self::Decision { .. } => "decision",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub server: Uuid,
    pub session: Uuid,
    pub seq: u32,
    pub client_build: u32,
    pub base_unix_ms: u64,
    pub base_session_ms: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub header: Header,
    /// The server's player ids and the accounts they belonged to, as the game knew them.
    pub players: Vec<(u32, Uuid)>,
    pub records: Vec<Record>,
}

impl Batch {
    /// About what the batch costs in memory, for the buffer's cap.
    pub fn cost(&self) -> usize {
        BATCH_OVERHEAD
            + self.records.len() * std::mem::size_of::<Record>()
            + self.players.len() * std::mem::size_of::<(u32, Uuid)>()
    }

    /// The account of a player the batch names.
    pub fn account_of(&self, player: u32) -> Option<Uuid> {
        self.players
            .iter()
            .find(|(player_index, _)| *player_index == player)
            .map(|(_, account)| *account)
    }
}

/// Why a batch was refused: an error code and a message for the developer.
#[derive(Debug, PartialEq, Eq)]
pub struct WireError {
    pub code: &'static str,
    pub message: String,
}

fn bad(message: impl Into<String>) -> WireError {
    WireError {
        code: "bad_batch",
        message: message.into(),
    }
}

/// Reads the batch front to back; running out of bytes is an error.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

const ENDS: &str = "the batch ends inside it";

impl<'a> Cursor<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = self.at.checked_add(N).ok_or(ENDS)?;
        let result: [u8; N] = self
            .bytes
            .get(self.at..end)
            .and_then(|slice| slice.try_into().ok())
            .ok_or(ENDS)?;
        self.at = end;
        Ok(result)
    }

    fn u8(&mut self) -> Result<u8, String> {
        self.take::<1>().map(|bytes| bytes[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        self.take().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Result<u32, String> {
        self.take().map(u32::from_le_bytes)
    }

    fn i32(&mut self) -> Result<i32, String> {
        self.take().map(i32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64, String> {
        self.take().map(u64::from_le_bytes)
    }

    fn f32(&mut self) -> Result<f32, String> {
        self.take().map(f32::from_le_bytes)
    }

    fn uuid(&mut self) -> Result<Uuid, String> {
        self.take().map(Uuid::from_bytes)
    }

    fn entity_kind(&mut self) -> Result<EntityKind, String> {
        let value = self.u8()?;
        EntityKind::from_u8(value).ok_or_else(|| format!("entity_kind {value} is not 0 to 4"))
    }

    fn flag(&mut self, name: &str) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(format!("{name} is {value}; it must be 0 or 1")),
        }
    }

    fn rest(&self) -> usize {
        self.bytes.len() - self.at
    }
}

/// Decompresses a request body (one zstd frame) to at most `limit` bytes.
pub fn decompress(body: &[u8], limit: usize) -> Result<Vec<u8>, WireError> {
    use std::io::Read;
    let decoder =
        zstd::stream::read::Decoder::new(body).map_err(|_| bad("the body is not a zstd frame"))?;
    let mut result = Vec::new();
    decoder
        .take(limit as u64 + 1)
        .read_to_end(&mut result)
        .map_err(|_| bad("the body is not a valid zstd frame"))?;
    if result.len() > limit {
        return Err(WireError {
            code: "too_large",
            message: format!("a batch is at most {limit} bytes decompressed"),
        });
    }
    Ok(result)
}

/// Reads and checks a decompressed batch.
pub fn parse(bytes: &[u8]) -> Result<Batch, WireError> {
    let mut cursor = Cursor { bytes, at: 0 };
    let (header, record_count, player_count) = read_header(&mut cursor)?;
    let mut players = Vec::with_capacity(player_count);
    for i in 0..player_count {
        let entry = (|| Ok::<_, String>((cursor.u32()?, cursor.uuid()?)))()
            .map_err(|message| bad(format!("player {i}: {message}")))?;
        players.push(entry);
    }
    let mut records = Vec::with_capacity(record_count);
    for i in 0..record_count {
        let record =
            read_record(&mut cursor).map_err(|message| bad(format!("record {i}: {message}")))?;
        records.push(record);
    }
    if cursor.rest() != 0 {
        return Err(bad(format!(
            "{} bytes follow the last record; record_count may be wrong",
            cursor.rest()
        )));
    }
    Ok(Batch {
        header,
        players,
        records,
    })
}

/// The header, with the record and player counts, checked against the limits and against
/// the bytes that follow.
fn read_header(cursor: &mut Cursor<'_>) -> Result<(Header, usize, usize), WireError> {
    let short = |_| bad("the batch ends inside its header");
    if cursor.take::<4>().map_err(short)? != MAGIC {
        return Err(bad("the batch does not start with \"RVTM\""));
    }
    let version = cursor.u8().map_err(short)?;
    if version != VERSION {
        return Err(WireError {
            code: "unsupported_version",
            message: format!("batch version {version} is not supported; this portal reads 1"),
        });
    }
    let flags = cursor.u8().map_err(short)?;
    let reserved = cursor.u16().map_err(short)?;
    let header = Header {
        server: cursor.uuid().map_err(short)?,
        session: cursor.uuid().map_err(short)?,
        seq: cursor.u32().map_err(short)?,
        client_build: cursor.u32().map_err(short)?,
        base_unix_ms: cursor.u64().map_err(short)?,
        base_session_ms: cursor.u64().map_err(short)?,
    };
    let record_count = cursor.u32().map_err(short)? as usize;
    let player_count = cursor.u16().map_err(short)? as usize;
    let reserved_2 = cursor.u16().map_err(short)?;
    if flags != 0 || reserved != 0 || reserved_2 != 0 {
        return Err(bad("flags and reserved bytes must be 0 in version 1"));
    }
    if header.server.is_nil() || header.session.is_nil() {
        return Err(bad("server and session must not be the nil UUID"));
    }
    if record_count > MAX_RECORDS {
        return Err(WireError {
            code: "too_large",
            message: format!("a batch has at most {MAX_RECORDS} records"),
        });
    }
    if player_count > MAX_PLAYERS {
        return Err(bad(format!("a batch names at most {MAX_PLAYERS} players")));
    }
    // Refuse counts the bytes cannot hold before allocating.
    if record_count.saturating_mul(SHORTEST_RECORD) + player_count * PLAYER_ENTRY > cursor.rest() {
        return Err(bad("the batch is shorter than its counts say"));
    }
    Ok((header, record_count, player_count))
}

fn read_record(cursor: &mut Cursor<'_>) -> Result<Record, String> {
    let kind = cursor.u8()?;
    if !(1..=7).contains(&kind) {
        return Err(format!("unknown kind {kind}"));
    }
    let time = cursor.u32()?;
    let record = match kind {
        1 => Record::Position {
            t: time,
            x: cursor.f32()?,
            y: cursor.f32()?,
            z: cursor.f32()?,
            heading: cursor.f32()?,
        },
        2 => Record::Action {
            t: time,
            action: cursor.u16()?,
            weapon: cursor.u32()?,
            entity_kind: cursor.entity_kind()?,
            entity: cursor.u32()?,
            arg: cursor.i32()?,
        },
        3 => Record::Shot {
            t: time,
            weapon: cursor.u32()?,
            origin: [cursor.f32()?, cursor.f32()?, cursor.f32()?],
            direction: [cursor.f32()?, cursor.f32()?, cursor.f32()?],
        },
        4 => Record::Hit {
            t: time,
            entity_kind: cursor.entity_kind()?,
            entity: cursor.u32()?,
            weapon: cursor.u32()?,
            bone: cursor.u32()?,
            distance: cursor.f32()?,
        },
        5 => Record::Damage {
            t: time,
            given: cursor.flag("side")?,
            entity_kind: cursor.entity_kind()?,
            entity: cursor.u32()?,
            weapon: cursor.u32()?,
            bone: cursor.u32()?,
            amount: cursor.f32()?,
            health_after: cursor.f32()?,
            fatal: cursor.flag("fatal")?,
        },
        6 => Record::Death {
            t: time,
            entity_kind: cursor.entity_kind()?,
            entity: cursor.u32()?,
            weapon: cursor.u32()?,
            bone: cursor.u32()?,
        },
        7 => Record::Decision {
            t: time,
            decision: cursor.u16()?,
            entity_kind: cursor.entity_kind()?,
            entity: cursor.u32()?,
            weapon: cursor.u32()?,
            value: cursor.f32()?,
            code: cursor.u32()?,
        },
        other => return Err(format!("unknown kind {other}")),
    };
    check(&record).map_err(|message| format!("{} {message}", record.kind()))?;
    Ok(record)
}

fn finite(name: &str, value: f32) -> Result<(), String> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must be a finite number"))
    }
}

fn coord(name: &str, value: f32) -> Result<(), String> {
    finite(name, value)?;
    if value.abs() > MAX_COORD {
        return Err(format!(
            "{name} is out of the world (more than {MAX_COORD} from 0)"
        ));
    }
    Ok(())
}

fn check(record: &Record) -> Result<(), String> {
    if record.t() > MAX_OFFSET_MS {
        return Err(format!(
            "t is {} ms after the base; at most {MAX_OFFSET_MS}",
            record.t()
        ));
    }
    match *record {
        Record::Position {
            x, y, z, heading, ..
        } => {
            coord("x", x)?;
            coord("y", y)?;
            coord("z", z)?;
            finite("heading", heading)?;
        }
        Record::Action { .. } | Record::Death { .. } => {}
        Record::Shot {
            origin, direction, ..
        } => {
            for (name, value) in ["origin.x", "origin.y", "origin.z"].iter().zip(origin) {
                coord(name, value)?;
            }
            for (name, value) in ["direction.x", "direction.y", "direction.z"]
                .iter()
                .zip(direction)
            {
                finite(name, value)?;
            }
            let length = direction
                .iter()
                .map(|value| value * value)
                .sum::<f32>()
                .sqrt();
            if (length - 1.0).abs() > UNIT_TOLERANCE {
                return Err(format!(
                    "direction must be a unit vector (its length is {length})"
                ));
            }
        }
        Record::Hit { distance, .. } => {
            finite("distance", distance)?;
            if !(0.0..=MAX_DISTANCE).contains(&distance) {
                return Err(format!("distance must be 0 to {MAX_DISTANCE} metres"));
            }
        }
        Record::Damage {
            amount,
            health_after,
            ..
        } => {
            finite("amount", amount)?;
            finite("health_after", health_after)?;
            if amount < 0.0 {
                return Err("amount must not be negative".into());
            }
            if health_after < -1.0 {
                return Err("health_after must be -1 (unknown) or more".into());
            }
        }
        Record::Decision { value, .. } => finite("value", value)?,
    }
    Ok(())
}

/// Builds batches the way the game must: for tests and docs/telemetry.md's example.
#[doc(hidden)]
pub mod encode {
    use super::*;

    pub fn header(header: &Header, records: usize, players: &[(u32, Uuid)]) -> Vec<u8> {
        let mut result = Vec::with_capacity(HEADER_LEN);
        result.extend_from_slice(&MAGIC);
        result.push(VERSION);
        result.push(0);
        result.extend_from_slice(&0u16.to_le_bytes());
        result.extend_from_slice(header.server.as_bytes());
        result.extend_from_slice(header.session.as_bytes());
        result.extend_from_slice(&header.seq.to_le_bytes());
        result.extend_from_slice(&header.client_build.to_le_bytes());
        result.extend_from_slice(&header.base_unix_ms.to_le_bytes());
        result.extend_from_slice(&header.base_session_ms.to_le_bytes());
        result.extend_from_slice(&(records as u32).to_le_bytes());
        result.extend_from_slice(&(players.len() as u16).to_le_bytes());
        result.extend_from_slice(&0u16.to_le_bytes());
        for (player, account) in players {
            result.extend_from_slice(&player.to_le_bytes());
            result.extend_from_slice(account.as_bytes());
        }
        result
    }

    pub fn record(result: &mut Vec<u8>, record: &Record) {
        fn put_f32(result: &mut Vec<u8>, value: f32) {
            result.extend_from_slice(&value.to_le_bytes());
        }
        match *record {
            Record::Position {
                t,
                x,
                y,
                z,
                heading,
            } => {
                result.push(1);
                result.extend_from_slice(&t.to_le_bytes());
                for value in [x, y, z, heading] {
                    put_f32(result, value);
                }
            }
            Record::Action {
                t,
                action,
                weapon,
                entity_kind,
                entity,
                arg,
            } => {
                result.push(2);
                result.extend_from_slice(&t.to_le_bytes());
                result.extend_from_slice(&action.to_le_bytes());
                result.extend_from_slice(&weapon.to_le_bytes());
                result.push(entity_kind as u8);
                result.extend_from_slice(&entity.to_le_bytes());
                result.extend_from_slice(&arg.to_le_bytes());
            }
            Record::Shot {
                t,
                weapon,
                origin,
                direction,
            } => {
                result.push(3);
                result.extend_from_slice(&t.to_le_bytes());
                result.extend_from_slice(&weapon.to_le_bytes());
                for value in origin.into_iter().chain(direction) {
                    put_f32(result, value);
                }
            }
            Record::Hit {
                t,
                entity_kind,
                entity,
                weapon,
                bone,
                distance,
            } => {
                result.push(4);
                result.extend_from_slice(&t.to_le_bytes());
                result.push(entity_kind as u8);
                result.extend_from_slice(&entity.to_le_bytes());
                result.extend_from_slice(&weapon.to_le_bytes());
                result.extend_from_slice(&bone.to_le_bytes());
                put_f32(result, distance);
            }
            Record::Damage {
                t,
                given,
                entity_kind,
                entity,
                weapon,
                bone,
                amount,
                health_after,
                fatal,
            } => {
                result.push(5);
                result.extend_from_slice(&t.to_le_bytes());
                result.push(given as u8);
                result.push(entity_kind as u8);
                result.extend_from_slice(&entity.to_le_bytes());
                result.extend_from_slice(&weapon.to_le_bytes());
                result.extend_from_slice(&bone.to_le_bytes());
                put_f32(result, amount);
                put_f32(result, health_after);
                result.push(fatal as u8);
            }
            Record::Death {
                t,
                entity_kind,
                entity,
                weapon,
                bone,
            } => {
                result.push(6);
                result.extend_from_slice(&t.to_le_bytes());
                result.push(entity_kind as u8);
                result.extend_from_slice(&entity.to_le_bytes());
                result.extend_from_slice(&weapon.to_le_bytes());
                result.extend_from_slice(&bone.to_le_bytes());
            }
            Record::Decision {
                t,
                decision,
                entity_kind,
                entity,
                weapon,
                value,
                code,
            } => {
                result.push(7);
                result.extend_from_slice(&t.to_le_bytes());
                result.extend_from_slice(&decision.to_le_bytes());
                result.push(entity_kind as u8);
                result.extend_from_slice(&entity.to_le_bytes());
                result.extend_from_slice(&weapon.to_le_bytes());
                put_f32(result, value);
                result.extend_from_slice(&code.to_le_bytes());
            }
        }
    }

    /// A whole batch, uncompressed.
    pub fn batch(batch: &Batch) -> Vec<u8> {
        let mut result = header(&batch.header, batch.records.len(), &batch.players);
        for batch_record in &batch.records {
            record(&mut result, batch_record);
        }
        result
    }
}
