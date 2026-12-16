// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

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
//!  44  client_build   u32: the game client's build number (0 if unknown)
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
    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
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
        256 + self.records.len() * std::mem::size_of::<Record>()
            + self.players.len() * std::mem::size_of::<(u32, Uuid)>()
    }

    /// The account of a player the batch names.
    pub fn account_of(&self, player: u32) -> Option<Uuid> {
        self.players
            .iter()
            .find(|(p, _)| *p == player)
            .map(|(_, a)| *a)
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
        let out: [u8; N] = self
            .bytes
            .get(self.at..end)
            .and_then(|b| b.try_into().ok())
            .ok_or(ENDS)?;
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, String> {
        self.take::<1>().map(|b| b[0])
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
        let v = self.u8()?;
        EntityKind::from_u8(v).ok_or_else(|| format!("entity_kind {v} is not 0 to 4"))
    }

    fn flag(&mut self, name: &str) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(format!("{name} is {v}; it must be 0 or 1")),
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
    let mut out = Vec::new();
    decoder
        .take(limit as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| bad("the body is not a valid zstd frame"))?;
    if out.len() > limit {
        return Err(WireError {
            code: "too_large",
            message: format!("a batch is at most {limit} bytes decompressed"),
        });
    }
    Ok(out)
}

/// Reads and checks a decompressed batch.
pub fn parse(bytes: &[u8]) -> Result<Batch, WireError> {
    let mut c = Cursor { bytes, at: 0 };
    let (header, record_count, player_count) = read_header(&mut c)?;
    let mut players = Vec::with_capacity(player_count);
    for i in 0..player_count {
        let entry = (|| Ok::<_, String>((c.u32()?, c.uuid()?)))()
            .map_err(|m| bad(format!("player {i}: {m}")))?;
        players.push(entry);
    }
    let mut records = Vec::with_capacity(record_count);
    for i in 0..record_count {
        let record = read_record(&mut c).map_err(|m| bad(format!("record {i}: {m}")))?;
        records.push(record);
    }
    if c.rest() != 0 {
        return Err(bad(format!(
            "{} bytes follow the last record; record_count may be wrong",
            c.rest()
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
fn read_header(c: &mut Cursor<'_>) -> Result<(Header, usize, usize), WireError> {
    let short = |_| bad("the batch ends inside its header");
    if c.take::<4>().map_err(short)? != MAGIC {
        return Err(bad("the batch does not start with \"RVTM\""));
    }
    let version = c.u8().map_err(short)?;
    if version != VERSION {
        return Err(WireError {
            code: "unsupported_version",
            message: format!("batch version {version} is not supported; this portal reads 1"),
        });
    }
    let flags = c.u8().map_err(short)?;
    let reserved = c.u16().map_err(short)?;
    let header = Header {
        server: c.uuid().map_err(short)?,
        session: c.uuid().map_err(short)?,
        seq: c.u32().map_err(short)?,
        client_build: c.u32().map_err(short)?,
        base_unix_ms: c.u64().map_err(short)?,
        base_session_ms: c.u64().map_err(short)?,
    };
    let record_count = c.u32().map_err(short)? as usize;
    let player_count = c.u16().map_err(short)? as usize;
    let reserved_2 = c.u16().map_err(short)?;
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
    // The shortest record is 18 bytes: refuse counts the bytes cannot hold before allocating.
    if record_count.saturating_mul(18) + player_count * 20 > c.rest() {
        return Err(bad("the batch is shorter than its counts say"));
    }
    Ok((header, record_count, player_count))
}

fn read_record(c: &mut Cursor<'_>) -> Result<Record, String> {
    let kind = c.u8()?;
    if !(1..=7).contains(&kind) {
        return Err(format!("unknown kind {kind}"));
    }
    let t = c.u32()?;
    let record = match kind {
        1 => Record::Position {
            t,
            x: c.f32()?,
            y: c.f32()?,
            z: c.f32()?,
            heading: c.f32()?,
        },
        2 => Record::Action {
            t,
            action: c.u16()?,
            weapon: c.u32()?,
            entity_kind: c.entity_kind()?,
            entity: c.u32()?,
            arg: c.i32()?,
        },
        3 => Record::Shot {
            t,
            weapon: c.u32()?,
            origin: [c.f32()?, c.f32()?, c.f32()?],
            direction: [c.f32()?, c.f32()?, c.f32()?],
        },
        4 => Record::Hit {
            t,
            entity_kind: c.entity_kind()?,
            entity: c.u32()?,
            weapon: c.u32()?,
            bone: c.u32()?,
            distance: c.f32()?,
        },
        5 => Record::Damage {
            t,
            given: c.flag("side")?,
            entity_kind: c.entity_kind()?,
            entity: c.u32()?,
            weapon: c.u32()?,
            bone: c.u32()?,
            amount: c.f32()?,
            health_after: c.f32()?,
            fatal: c.flag("fatal")?,
        },
        6 => Record::Death {
            t,
            entity_kind: c.entity_kind()?,
            entity: c.u32()?,
            weapon: c.u32()?,
            bone: c.u32()?,
        },
        7 => Record::Decision {
            t,
            decision: c.u16()?,
            entity_kind: c.entity_kind()?,
            entity: c.u32()?,
            weapon: c.u32()?,
            value: c.f32()?,
            code: c.u32()?,
        },
        other => return Err(format!("unknown kind {other}")),
    };
    check(&record).map_err(|m| format!("{} {m}", record.kind()))?;
    Ok(record)
}

fn finite(name: &str, v: f32) -> Result<(), String> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must be a finite number"))
    }
}

fn coord(name: &str, v: f32) -> Result<(), String> {
    finite(name, v)?;
    if v.abs() > MAX_COORD {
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
            for (name, v) in ["origin.x", "origin.y", "origin.z"].iter().zip(origin) {
                coord(name, v)?;
            }
            for (name, v) in ["direction.x", "direction.y", "direction.z"]
                .iter()
                .zip(direction)
            {
                finite(name, v)?;
            }
            let length = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
            if (length - 1.0).abs() > 0.01 {
                return Err(format!(
                    "direction must be a unit vector (its length is {length})"
                ));
            }
        }
        Record::Hit { distance, .. } => {
            finite("distance", distance)?;
            if !(0.0..=10_000.0).contains(&distance) {
                return Err("distance must be 0 to 10000 metres".into());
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

    pub fn header(h: &Header, records: usize, players: &[(u32, Uuid)]) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER_LEN);
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        out.push(0);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(h.server.as_bytes());
        out.extend_from_slice(h.session.as_bytes());
        out.extend_from_slice(&h.seq.to_le_bytes());
        out.extend_from_slice(&h.client_build.to_le_bytes());
        out.extend_from_slice(&h.base_unix_ms.to_le_bytes());
        out.extend_from_slice(&h.base_session_ms.to_le_bytes());
        out.extend_from_slice(&(records as u32).to_le_bytes());
        out.extend_from_slice(&(players.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        for (player, account) in players {
            out.extend_from_slice(&player.to_le_bytes());
            out.extend_from_slice(account.as_bytes());
        }
        out
    }

    pub fn record(out: &mut Vec<u8>, r: &Record) {
        fn f(out: &mut Vec<u8>, v: f32) {
            out.extend_from_slice(&v.to_le_bytes());
        }
        match *r {
            Record::Position {
                t,
                x,
                y,
                z,
                heading,
            } => {
                out.push(1);
                out.extend_from_slice(&t.to_le_bytes());
                for v in [x, y, z, heading] {
                    f(out, v);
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
                out.push(2);
                out.extend_from_slice(&t.to_le_bytes());
                out.extend_from_slice(&action.to_le_bytes());
                out.extend_from_slice(&weapon.to_le_bytes());
                out.push(entity_kind as u8);
                out.extend_from_slice(&entity.to_le_bytes());
                out.extend_from_slice(&arg.to_le_bytes());
            }
            Record::Shot {
                t,
                weapon,
                origin,
                direction,
            } => {
                out.push(3);
                out.extend_from_slice(&t.to_le_bytes());
                out.extend_from_slice(&weapon.to_le_bytes());
                for v in origin.into_iter().chain(direction) {
                    f(out, v);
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
                out.push(4);
                out.extend_from_slice(&t.to_le_bytes());
                out.push(entity_kind as u8);
                out.extend_from_slice(&entity.to_le_bytes());
                out.extend_from_slice(&weapon.to_le_bytes());
                out.extend_from_slice(&bone.to_le_bytes());
                f(out, distance);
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
                out.push(5);
                out.extend_from_slice(&t.to_le_bytes());
                out.push(given as u8);
                out.push(entity_kind as u8);
                out.extend_from_slice(&entity.to_le_bytes());
                out.extend_from_slice(&weapon.to_le_bytes());
                out.extend_from_slice(&bone.to_le_bytes());
                f(out, amount);
                f(out, health_after);
                out.push(fatal as u8);
            }
            Record::Death {
                t,
                entity_kind,
                entity,
                weapon,
                bone,
            } => {
                out.push(6);
                out.extend_from_slice(&t.to_le_bytes());
                out.push(entity_kind as u8);
                out.extend_from_slice(&entity.to_le_bytes());
                out.extend_from_slice(&weapon.to_le_bytes());
                out.extend_from_slice(&bone.to_le_bytes());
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
                out.push(7);
                out.extend_from_slice(&t.to_le_bytes());
                out.extend_from_slice(&decision.to_le_bytes());
                out.push(entity_kind as u8);
                out.extend_from_slice(&entity.to_le_bytes());
                out.extend_from_slice(&weapon.to_le_bytes());
                f(out, value);
                out.extend_from_slice(&code.to_le_bytes());
            }
        }
    }

    /// A whole batch, uncompressed.
    pub fn batch(b: &Batch) -> Vec<u8> {
        let mut out = header(&b.header, b.records.len(), &b.players);
        for r in &b.records {
            record(&mut out, r);
        }
        out
    }
}
