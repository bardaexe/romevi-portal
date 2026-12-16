// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Player telemetry: what each player's game records for future anti-cheat work (positions,
//! actions, shots, hits, damage and deaths, the server's decisions), sent by ROME VI's own code
//! in the game straight to the portal as the signed-in player, never through the game server.
//! `docs/telemetry.md` has the wire format and what the launcher and the game do.
//!
//! The ingest endpoint only checks a batch and puts it in memory ([`Telemetry::accept`]); it
//! never waits on storage. A background task ([`Telemetry::run`]) writes the buffer to the
//! bucket every few minutes (sooner when it fills, and once more on shutdown): one Parquet file
//! per player and server per flush, under `telemetry/v1/account=<id>/date=<day>/`, so one prefix
//! holds a player's data and deleting the account deletes that prefix
//! ([`Telemetry::forget_account`]). The bucket's lifecycle rule deletes files after 90 days.
//!
//! Memory is bounded: past [`BUFFER_CAP`] the oldest batches are dropped (logged), and batches a
//! flush could not store go back to the front of the queue, so an unreachable bucket costs the
//! oldest data, never unbounded memory and never a slow request.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::{StreamExt, TryStreamExt};
use object_store::aws::AmazonS3Builder;
use object_store::memory::InMemory;
use object_store::path::Path;
use object_store::{ObjectStore, PutPayload};
use rand::RngCore;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use super::file;
use super::store;
use super::wire::Batch;
use crate::platform::config::TelemetryConfig;

/// Nanoseconds in a millisecond.
const NANOS_PER_MS: i128 = 1_000_000;
/// Random bytes in this process's id, which keeps its files apart from another's.
const INSTANCE_ID_BYTES: usize = 4;

/// The token's `typ`: see `crate::platform::signing`.
pub const TOKEN_TYPE: &str = "romevi-telemetry+jwt";
/// The token's `aud`: only the telemetry endpoint takes it.
pub const TOKEN_AUDIENCE: &str = "romevi-telemetry";
/// How long a telemetry token holds, in seconds.
pub const TOKEN_SECONDS: i64 = 3600;
/// A request body (compressed) at most.
pub const MAX_BODY: usize = 256 * 1024;
/// A batch decompressed at most.
pub const MAX_PAYLOAD: usize = 4 * 1024 * 1024;
/// The Content-Type of a batch.
pub const CONTENT_TYPE: &str = "application/vnd.romevi.telemetry+zstd";
/// What the buffer may hold in memory, about, before the oldest batches are dropped.
pub const BUFFER_CAP: usize = 64 * 1024 * 1024;
/// How often the buffer is written to the bucket.
pub const FLUSH_EVERY: Duration = Duration::from_secs(180);
/// How long a batch's (session, seq) is remembered, so a retried batch is not stored twice.
const SEEN_FOR_MS: i64 = 3_600_000;
/// Files stored at once during a flush.
const PUTS_AT_ONCE: usize = 8;

/// A player's telemetry prefix in the bucket.
/// A flush's day (`2026-12-16`, its files' partition) and time stamp (`20261216T093000Z`).
fn file_times(now: OffsetDateTime) -> (String, String) {
    let day = format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    );
    let stamp = format!(
        "{day}T{:02}{:02}{:02}Z",
        now.hour(),
        now.minute(),
        now.second()
    )
    .replace('-', "");
    (day, stamp)
}

pub fn prefix(account: Uuid) -> String {
    format!("telemetry/v1/account={account}/")
}

struct Pending {
    account: Uuid,
    received_ms: i64,
    batch: Batch,
    cost: usize,
}

#[derive(Default)]
struct Buffer {
    queue: VecDeque<Pending>,
    cost: usize,
    /// (account, session, seq) → when it was accepted.
    seen: HashMap<(Uuid, Uuid, u32), i64>,
}

impl Buffer {
    /// Drops the oldest batches until the buffer fits; returns how many were dropped.
    fn trim(&mut self, cap: usize) -> (usize, usize) {
        let (mut batches, mut records) = (0, 0);
        while self.cost > cap {
            let Some(old) = self.queue.pop_front() else {
                self.cost = 0;
                break;
            };
            self.cost -= old.cost;
            batches += 1;
            records += old.batch.records.len();
        }
        (batches, records)
    }
}

struct Shared {
    store: Arc<dyn ObjectStore>,
    db: PgPool,
    buffer: Mutex<Buffer>,
    cap: usize,
    /// Wakes the flush task early when the buffer is half full.
    wake: tokio::sync::Notify,
    /// One flush (or account deletion) at a time.
    flushing: tokio::sync::Mutex<()>,
    /// Names this process's files apart from other instances'.
    instance: String,
    files: AtomicU64,
}

/// The telemetry buffer and its bucket. Cheap to clone.
#[derive(Clone)]
pub struct Telemetry(Arc<Shared>);

/// What [`Telemetry::accept`] did with a batch.
#[derive(Debug, PartialEq, Eq)]
pub enum Accepted {
    Buffered,
    /// The same (session, seq) came before: answered as accepted, kept once.
    Duplicate,
}

/// What a flush did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Flushed {
    pub files: usize,
    pub batches: usize,
    pub records: usize,
    /// Batches whose file could not be stored, put back in the buffer.
    pub failed: usize,
    /// Batches of accounts deleted meanwhile, dropped.
    pub orphaned: usize,
}

fn now_ms() -> i64 {
    (OffsetDateTime::now_utc().unix_timestamp_nanos() / NANOS_PER_MS) as i64
}

impl Telemetry {
    pub fn new(config: &TelemetryConfig, db: PgPool) -> anyhow::Result<Self> {
        let store: Arc<dyn ObjectStore> = match config {
            TelemetryConfig::S3 {
                endpoint,
                bucket,
                access_key_id,
                secret_access_key,
            } => Arc::new(
                AmazonS3Builder::new()
                    .with_endpoint(endpoint)
                    .with_bucket_name(bucket)
                    .with_region("auto")
                    .with_access_key_id(access_key_id)
                    .with_secret_access_key(secret_access_key.as_str())
                    .with_virtual_hosted_style_request(false)
                    .build()?,
            ),
            TelemetryConfig::Memory => Arc::new(InMemory::new()),
        };
        Ok(Self::with_store(store, db, BUFFER_CAP))
    }

    /// Around any store (tests use memory, or one that fails).
    pub fn with_store(store: Arc<dyn ObjectStore>, db: PgPool, cap: usize) -> Self {
        let mut id = [0u8; INSTANCE_ID_BYTES];
        rand::thread_rng().fill_bytes(&mut id);
        Self(Arc::new(Shared {
            store,
            db,
            buffer: Mutex::default(),
            cap,
            wake: tokio::sync::Notify::new(),
            flushing: tokio::sync::Mutex::new(()),
            instance: hex::encode(id),
            files: AtomicU64::new(0),
        }))
    }

    pub fn store(&self) -> &Arc<dyn ObjectStore> {
        &self.0.store
    }

    /// Batches and records waiting in this instance's buffer.
    pub fn buffered(&self) -> (usize, usize) {
        let buffer = self
            .0
            .buffer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            buffer.queue.len(),
            buffer
                .queue
                .iter()
                .map(|pending| pending.batch.records.len())
                .sum(),
        )
    }

    /// Puts a checked batch in the buffer. Never waits on storage.
    pub fn accept(&self, account: Uuid, batch: Batch) -> Accepted {
        let received_ms = now_ms();
        let cost = batch.cost();
        let (dropped, half_full) = {
            let mut buffer = self
                .0
                .buffer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let key = (account, batch.header.session, batch.header.seq);
            if buffer.seen.contains_key(&key) {
                return Accepted::Duplicate;
            }
            buffer.seen.insert(key, received_ms);
            buffer.queue.push_back(Pending {
                account,
                received_ms,
                batch,
                cost,
            });
            buffer.cost += cost;
            let dropped = buffer.trim(self.0.cap);
            (dropped, buffer.cost > self.0.cap / 2)
        };
        if dropped.0 > 0 {
            tracing::warn!(
                batches = dropped.0,
                records = dropped.1,
                "telemetry buffer full: dropped the oldest batches"
            );
        }
        if half_full {
            self.0.wake.notify_one();
        }
        Accepted::Buffered
    }

    /// Writes everything buffered to the bucket: one file per player and server. Files that
    /// could not be stored go back to the buffer for the next flush.
    pub async fn flush(&self) -> anyhow::Result<Flushed> {
        let _one = self.0.flushing.lock().await;
        let taken = self.take();
        let mut done = Flushed::default();
        if taken.is_empty() {
            return Ok(done);
        }
        let groups = match self.by_player_and_server(taken, &mut done).await {
            Ok(groups) => groups,
            Err((taken, error)) => {
                self.requeue(taken);
                return Err(error.into());
            }
        };
        let (day, stamp) = file_times(OffsetDateTime::now_utc());
        let results: Vec<(Vec<Pending>, anyhow::Result<()>)> =
            futures::stream::iter(groups.into_iter().map(|((account, server), batches)| {
                let number = self.0.files.fetch_add(1, Ordering::Relaxed);
                let key = format!(
                    "{}date={day}/{server}-{stamp}-{}{number:04}.parquet",
                    prefix(account),
                    self.0.instance
                );
                self.store_file(account, key, batches)
            }))
            .buffer_unordered(PUTS_AT_ONCE)
            .collect()
            .await;
        self.count(results, &mut done);
        Ok(done)
    }

    /// Everything buffered, the buffer emptied; the duplicate guard forgets what is old.
    fn take(&self) -> Vec<Pending> {
        let mut buffer = self
            .0
            .buffer
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let old = now_ms() - SEEN_FOR_MS;
        buffer.seen.retain(|_, at| *at > old);
        buffer.cost = 0;
        buffer.queue.drain(..).collect()
    }

    /// The batches by player and server. Accounts deleted since their batches came (on any
    /// instance) are not written: counted as orphaned. On a database error, the batches back.
    async fn by_player_and_server(
        &self,
        taken: Vec<Pending>,
        done: &mut Flushed,
    ) -> Result<BTreeMap<(Uuid, Uuid), Vec<Pending>>, (Vec<Pending>, sqlx::Error)> {
        let accounts: Vec<Uuid> = taken
            .iter()
            .map(|pending| pending.account)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let live: HashSet<Uuid> = match store::live_accounts(&self.0.db, &accounts).await {
            Ok(ids) => ids.into_iter().collect(),
            Err(error) => return Err((taken, error)),
        };
        let mut groups: BTreeMap<(Uuid, Uuid), Vec<Pending>> = BTreeMap::new();
        for pending in taken {
            if live.contains(&pending.account) {
                groups
                    .entry((pending.account, pending.batch.header.server))
                    .or_default()
                    .push(pending);
            } else {
                done.orphaned += 1;
            }
        }
        Ok(groups)
    }

    /// Counts what was stored; what was not goes back to the buffer, oldest first.
    fn count(&self, results: Vec<(Vec<Pending>, anyhow::Result<()>)>, done: &mut Flushed) {
        let mut failed = Vec::new();
        for (batches, result) in results {
            match result {
                Ok(()) => {
                    done.files += 1;
                    done.batches += batches.len();
                    done.records += batches
                        .iter()
                        .map(|pending| pending.batch.records.len())
                        .sum::<usize>();
                }
                Err(error) => {
                    tracing::warn!(error = %error, batches = batches.len(), "could not store a telemetry file; kept for the next flush");
                    done.failed += batches.len();
                    failed.extend(batches);
                }
            }
        }
        if !failed.is_empty() {
            failed.sort_by_key(|pending| pending.received_ms);
            self.requeue(failed);
        }
        if done.files > 0 || done.failed > 0 {
            tracing::info!(
                files = done.files,
                batches = done.batches,
                records = done.records,
                failed = done.failed,
                orphaned = done.orphaned,
                "telemetry flushed"
            );
        }
    }

    async fn store_file(
        &self,
        account: Uuid,
        key: String,
        batches: Vec<Pending>,
    ) -> (Vec<Pending>, anyhow::Result<()>) {
        let (batches, bytes) = match tokio::task::spawn_blocking(move || {
            let received: Vec<file::Received<'_>> = batches
                .iter()
                .map(|pending| file::Received {
                    received_ms: pending.received_ms,
                    batch: &pending.batch,
                })
                .collect();
            let bytes = file::write(account, &received);
            drop(received);
            (batches, bytes)
        })
        .await
        {
            Ok(done) => done,
            Err(error) => return (Vec::new(), Err(error.into())),
        };
        let bytes = match bytes {
            Ok(bytes) => bytes,
            // A file that cannot be written now never will be: drop it rather than retry.
            Err(error) => {
                tracing::error!(error = %error, "could not write a telemetry file; its batches are dropped");
                return (Vec::new(), Ok(()));
            }
        };
        let result = async {
            self.0
                .store
                .put(&Path::parse(&key)?, PutPayload::from(bytes))
                .await?;
            anyhow::Ok(())
        }
        .await;
        (batches, result)
    }

    /// Puts batches back at the front (they are the oldest), then trims to the cap.
    fn requeue(&self, batches: Vec<Pending>) {
        let dropped = {
            let mut buffer = self
                .0
                .buffer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            for pending in batches.into_iter().rev() {
                buffer.cost += pending.cost;
                buffer.queue.push_front(pending);
            }
            buffer.trim(self.0.cap)
        };
        if dropped.0 > 0 {
            tracing::warn!(
                batches = dropped.0,
                records = dropped.1,
                "telemetry storage unreachable and the buffer full: dropped the oldest batches"
            );
        }
    }

    /// Deletes a player's telemetry: what this instance holds and their prefix in the bucket.
    /// Returns the number of files deleted.
    pub async fn forget_account(&self, account: Uuid) -> anyhow::Result<usize> {
        // A flush under way finishes first, so nothing it writes outlives this.
        let _one = self.0.flushing.lock().await;
        {
            let mut buffer = self
                .0
                .buffer
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut freed = 0;
            buffer.queue.retain(|pending| {
                let keep = pending.account != account;
                if !keep {
                    freed += pending.cost;
                }
                keep
            });
            buffer.cost -= freed;
            buffer
                .seen
                .retain(|(seen_account, _, _), _| *seen_account != account);
        }
        let store = &self.0.store;
        let prefix = Path::parse(prefix(account))?;
        let paths = store
            .list(Some(&prefix))
            .map_ok(|meta| meta.location)
            .boxed();
        let deleted: Vec<Path> = store.delete_stream(paths).try_collect().await?;
        Ok(deleted.len())
    }

    /// Flushes every [`FLUSH_EVERY`], or sooner when the buffer is half full. Runs for the life
    /// of the process; the server flushes once more on shutdown.
    pub async fn run(self) {
        let mut tick = tokio::time::interval(FLUSH_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        tick.tick().await;
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = self.0.wake.notified() => {}
            }
            if let Err(error) = self.flush().await {
                tracing::warn!(error = %error, "telemetry flush failed; batches kept for the next one");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::wire::{self, Batch, EntityKind, Header, Record};
    use super::*;

    pub(crate) fn sample(server: Uuid, session: Uuid, seq: u32) -> Batch {
        let other = Uuid::new_v4();
        Batch {
            header: Header {
                server,
                session,
                seq,
                client_build: 12,
                base_unix_ms: 1_765_600_000_000,
                base_session_ms: 60_000,
            },
            players: vec![(3, other)],
            records: vec![
                Record::Position {
                    t: 0,
                    x: 1.0,
                    y: 2.0,
                    z: 3.0,
                    heading: 90.0,
                },
                Record::Action {
                    t: 50,
                    action: 6,
                    weapon: 0,
                    entity_kind: EntityKind::Vehicle,
                    entity: 77,
                    arg: -1,
                },
                Record::Shot {
                    t: 100,
                    weapon: 0x1B06_D571,
                    origin: [1.0, 2.0, 4.0],
                    direction: [0.0, 1.0, 0.0],
                },
                Record::Hit {
                    t: 101,
                    entity_kind: EntityKind::Player,
                    entity: 3,
                    weapon: 0x1B06_D571,
                    bone: 31086,
                    distance: 12.5,
                },
                Record::Damage {
                    t: 102,
                    given: true,
                    entity_kind: EntityKind::Player,
                    entity: 3,
                    weapon: 0x1B06_D571,
                    bone: 31086,
                    amount: 40.0,
                    health_after: -1.0,
                    fatal: false,
                },
                Record::Death {
                    t: 200,
                    entity_kind: EntityKind::Player,
                    entity: 3,
                    weapon: 0x1B06_D571,
                    bone: 24816,
                },
                Record::Decision {
                    t: 210,
                    decision: 1,
                    entity_kind: EntityKind::Player,
                    entity: 3,
                    weapon: 0x1B06_D571,
                    value: 40.0,
                    code: 0,
                },
            ],
        }
    }

    #[test]
    fn a_batch_reads_back_as_written() {
        let batch = sample(Uuid::new_v4(), Uuid::new_v4(), 4);
        let bytes = wire::encode::batch(&batch);
        assert_eq!(wire::parse(&bytes).unwrap(), batch);
        let packed = zstd::encode_all(&bytes[..], 3).unwrap();
        assert_eq!(wire::decompress(&packed, MAX_PAYLOAD).unwrap(), bytes);
    }

    #[test]
    fn malformed_batches_are_refused_with_a_reason() {
        let batch = sample(Uuid::new_v4(), Uuid::new_v4(), 0);
        let good = wire::encode::batch(&batch);
        let code = |bytes: &[u8]| wire::parse(bytes).unwrap_err().code;
        assert_eq!(code(&good[..10]), "bad_batch");
        let mut bytes = good.clone();
        bytes[4] = 2;
        assert_eq!(code(&bytes), "unsupported_version");
        let mut bytes = good.clone();
        bytes.push(0);
        assert!(
            wire::parse(&bytes)
                .unwrap_err()
                .message
                .contains("follow the last record")
        );
        let mut bytes = good.clone();
        bytes.truncate(bytes.len() - 1);
        assert_eq!(code(&bytes), "bad_batch");
        let mut bad = batch.clone();
        bad.records[2] = Record::Shot {
            t: 0,
            weapon: 1,
            origin: [0.0; 3],
            direction: [0.0, 2.0, 0.0],
        };
        let error = wire::parse(&wire::encode::batch(&bad)).unwrap_err();
        assert!(
            error.message.contains("record 2: shot direction"),
            "{}",
            error.message
        );
        let mut bad = batch.clone();
        bad.records[0] = Record::Position {
            t: 0,
            x: f32::NAN,
            y: 0.0,
            z: 0.0,
            heading: 0.0,
        };
        assert_eq!(code(&wire::encode::batch(&bad)), "bad_batch");
        let mut bad = batch.clone();
        bad.records[0] = Record::Position {
            t: wire::MAX_OFFSET_MS + 1,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            heading: 0.0,
        };
        assert_eq!(code(&wire::encode::batch(&bad)), "bad_batch");
        // An unknown kind, and an entity kind out of range.
        let mut bytes = wire::encode::header(&batch.header, 1, &batch.players);
        bytes.push(9);
        bytes.extend_from_slice(&[0; 20]);
        assert!(
            wire::parse(&bytes)
                .unwrap_err()
                .message
                .contains("unknown kind 9")
        );
        let mut bytes = wire::encode::batch(&Batch {
            records: vec![batch.records[5]],
            ..batch.clone()
        });
        let at = wire::HEADER_LEN + 20 + 1 + 4;
        bytes[at] = 7;
        assert!(
            wire::parse(&bytes)
                .unwrap_err()
                .message
                .contains("entity_kind 7")
        );
        // A count the bytes cannot hold.
        let bytes = wire::encode::header(&batch.header, 50_000, &[]);
        assert_eq!(code(&bytes), "bad_batch");
        // Too much once decompressed.
        let packed = zstd::encode_all(&vec![0u8; 100][..], 3).unwrap();
        assert_eq!(wire::decompress(&packed, 99).unwrap_err().code, "too_large");
        assert_eq!(wire::decompress(b"nope", 99).unwrap_err().code, "bad_batch");
    }

    #[test]
    fn a_file_holds_every_record_with_its_columns() {
        use parquet::file::reader::{FileReader, SerializedFileReader};
        use parquet::record::RowAccessor;
        let account = Uuid::new_v4();
        let batch = sample(Uuid::new_v4(), Uuid::new_v4(), 2);
        let bytes = file::write(
            account,
            &[file::Received {
                received_ms: 1_765_600_100_000,
                batch: &batch,
            }],
        )
        .unwrap();
        let reader = SerializedFileReader::new(bytes::Bytes::from(bytes)).unwrap();
        let fields: Vec<String> = reader
            .metadata()
            .file_metadata()
            .schema_descr()
            .columns()
            .iter()
            .map(|column| column.name().to_owned())
            .collect();
        let column = |name: &str| fields.iter().position(|field| field == name).unwrap();
        let rows: Vec<_> = reader
            .get_row_iter(None)
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(rows.len(), batch.records.len());
        assert_eq!(
            rows[0].get_string(column("account")).unwrap(),
            &account.to_string()
        );
        assert_eq!(rows[0].get_string(column("kind")).unwrap(), "position");
        assert_eq!(rows[0].get_float(column("heading")).unwrap(), 90.0);
        assert_eq!(
            rows[2].get_timestamp_millis(column("time")).unwrap(),
            1_765_600_000_100
        );
        assert_eq!(rows[2].get_long(column("session_ms")).unwrap(), 60_100);
        assert_eq!(rows[2].get_float(column("dir_y")).unwrap(), 1.0);
        assert_eq!(rows[3].get_string(column("entity_kind")).unwrap(), "player");
        assert_eq!(
            rows[3].get_string(column("entity_account")).unwrap(),
            &batch.players[0].1.to_string()
        );
        assert_eq!(rows[3].get_long(column("bone")).unwrap(), 31086);
        assert_eq!(rows[4].get_string(column("side")).unwrap(), "given");
        assert!(rows[4].get_float(column("health_after")).is_err());
        assert_eq!(rows[6].get_int(column("decision")).unwrap(), 1);
        assert_eq!(rows[1].get_long(column("entity")).unwrap(), 77);
    }

    #[test]
    fn the_buffer_drops_the_oldest_when_full() {
        let mut buffer = Buffer::default();
        for i in 0..5 {
            let batch = sample(Uuid::new_v4(), Uuid::new_v4(), i);
            let cost = batch.cost();
            buffer.queue.push_back(Pending {
                account: Uuid::new_v4(),
                received_ms: 0,
                batch,
                cost,
            });
            buffer.cost += cost;
        }
        let one = buffer.queue[0].cost;
        assert_eq!(buffer.trim(one * 3).0, 2);
        assert_eq!(buffer.queue.len(), 3);
        assert_eq!(buffer.queue[0].batch.header.seq, 2);
    }
}
