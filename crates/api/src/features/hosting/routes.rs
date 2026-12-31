// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game server's session handlers.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::net::SocketAddr;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{Heartbeat, Lease, Release, StartSession};
use super::store::{self, NewLease};
use super::{HEARTBEAT_SECONDS, LEASE_SECONDS, PRESENCE_REWRITE_SECONDS, PRESENCE_SEEN_SECONDS};
use crate::features::{listing, reachability, whitelist};
use crate::identity::License;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::validate;
use crate::state::AppState;

/// The most player slots a server may report: a sanity bound on the reported number, the same
/// for every server.
const MAX_SLOTS: i32 = 2048;
/// The most characters in a session's short fields (version, game mode).
const FIELD_MAX: usize = 32;
/// The most characters in a server's host name.
const HOSTNAME_MAX: usize = 64;

/// The slots the server reports, within [`MAX_SLOTS`] (no report: [`MAX_SLOTS`]), and players
/// within that.
fn clamp_players(players: i32, max: i32) -> (i32, i32) {
    let max = if max <= 0 {
        MAX_SLOTS
    } else {
        max.min(MAX_SLOTS)
    };
    (players.clamp(0, max), max)
}

fn short(value: &str, max: usize) -> ApiResult<String> {
    validate::text(value, "invalid_field", 0, max)
}

/// The server key a session must carry (64 hex).
fn server_key(given: Option<&str>) -> ApiResult<[u8; 32]> {
    match given {
        Some(text) => reachability::parse_key(text)
            .ok_or_else(|| ApiError::bad("invalid_key", "the server key must be 64 hex digits")),
        None => Err(ApiError::bad(
            "invalid_key",
            "a server needs its server key in the session: update the server",
        )),
    }
}

async fn lease(
    state: &AppState,
    license: &License,
    max_players: i32,
    relayed: bool,
) -> ApiResult<Json<Lease>> {
    Ok(Json(Lease {
        server_id: license.server_id,
        lease_seconds: LEASE_SECONDS,
        heartbeat_seconds: HEARTBEAT_SECONDS,
        max_players,
        owner_id: license.owner_id,
        relayed,
        whitelist: whitelist::told(state, license.server_id).await?,
    }))
}

/// 409 `license_in_use`: another instance holds the lease.
async fn in_use(state: &AppState, server_id: Uuid) -> ApiResult<ApiError> {
    let left = store::seconds_left(&state.db, server_id).await?;
    Ok(ApiError::conflict(
        "license_in_use",
        format!(
            "another server is running with this license; it frees up {left} seconds after that server stops"
        ),
    ))
}

/// The lease the session asks for, checked. A relayed server's request address is not kept: its
/// lease starts unplaced.
fn new_lease(license: &License, ip: ClientIp, body: &StartSession) -> ApiResult<NewLease> {
    if body.port == 0 {
        return Err(ApiError::bad("invalid_port", "the port must be 1 to 65535"));
    }
    let version = short(&body.version, FIELD_MAX)?;
    let key = server_key(body.key.as_deref())?;
    let (players, max_players) = clamp_players(body.players, body.max_players);
    Ok(NewLease {
        server_id: license.server_id,
        instance_id: body.instance_id,
        address: if body.relayed {
            reachability::UNPLACED.to_owned()
        } else {
            ip.0.to_string()
        },
        port: i32::from(body.port),
        hostname: validate::shown(&body.hostname, "invalid_hostname", 0, HOSTNAME_MAX)?,
        game_mode: short(&body.game_mode, FIELD_MAX)?,
        version,
        players,
        max_players,
        seconds: LEASE_SECONDS,
        key,
        relayed: body.relayed,
        guard: match body.guard.as_str() {
            "standard" => "standard",
            "strict" => "strict",
            _ => "none",
        },
        waiting: reachability::WAITING_FOR_RELAY,
        unlisted: body.unlisted,
    })
}

pub async fn start_session(
    State(state): State<AppState>,
    ip: ClientIp,
    license: License,
    Json(body): Json<StartSession>,
) -> ApiResult<Json<Lease>> {
    let new = new_lease(&license, ip, &body)?;
    if store::take_lease(&state.db, &new).await?.is_none() {
        return Err(in_use(&state, license.server_id).await?);
    }
    store::record_peak(&state.db, license.server_id, new.players).await?;
    state
        .leases_known
        .mark((license.server_id, new.instance_id), ());
    reachability::lease_seen(&state);
    if let Some(locked) = body.whitelist_locked {
        whitelist::set_locked(&state, license.server_id, locked).await?;
    }
    listing::changed(&state).await;
    if new.relayed {
        // Nothing to probe until a heartbeat names the relay.
        return lease(&state, &license, new.max_players, true).await;
    }
    // Claimed for a probe above (`probed_at`): check now, so a new server is listed in seconds.
    let due = reachability::Due {
        server_id: license.server_id,
        address: new.address,
        port: new.port,
        version: new.version,
        transport_key: Some(Vec::from(new.key)),
    };
    tokio::spawn(reachability::check(state.clone(), due));
    lease(&state, &license, new.max_players, false).await
}

/// Where a relayed lease is reached, from a heartbeat's `relay`: the relay's public address and
/// port, or the unplaced address (no port) when it names none, or one that is not public.
fn relay_place(relay: Option<&str>) -> (String, Option<i32>) {
    let relay = relay
        .and_then(|text| text.trim().parse::<SocketAddr>().ok())
        .map(|address| SocketAddr::new(address.ip().to_canonical(), address.port()))
        .filter(|address| address.port() != 0 && reachability::is_public(address.ip()));
    match relay {
        Some(address) => (address.ip().to_string(), Some(i32::from(address.port()))),
        None => (reachability::UNPLACED.to_owned(), None),
    }
}

/// A relayed lease's heartbeat: moves the lease to the relay it names (or back to unplaced),
/// unlists it until the probe reached it there, and probes now when one is allowed.
async fn follow_relay(state: &AppState, held: (Uuid, Uuid), relay: Option<&str>) -> ApiResult<()> {
    let (address, port) = relay_place(relay);
    let placed = store::place(
        &state.db,
        held,
        (&address, port),
        (reachability::UNPLACED, reachability::WAITING_FOR_RELAY),
        reachability::PROBE_EVERY_SECONDS,
    )
    .await?;
    let Some((probe_now, due)) = placed else {
        return Ok(());
    };
    listing::changed(state).await;
    if probe_now {
        tokio::spawn(reachability::check(state.clone(), due));
    }
    Ok(())
}

/// The players' hash: the same set of accounts, in any order, gives the same number.
fn list_hash(ids: &[Uuid]) -> i64 {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    ids.dedup();
    let mut hasher = DefaultHasher::new();
    ids.hash(&mut hasher);
    i64::from_ne_bytes(hasher.finish().to_ne_bytes())
}

/// The accounts a heartbeat names, no more than the seats it has; anything that is not an account
/// id is ignored.
fn named_accounts(accounts: &[String], max_players: i32) -> Vec<Uuid> {
    accounts
        .iter()
        .filter_map(|address| address.parse().ok())
        .take(usize::try_from(max_players).unwrap_or(0))
        .collect()
}

pub async fn heartbeat(
    State(state): State<AppState>,
    license: License,
    ip: ClientIp,
    Json(body): Json<Heartbeat>,
) -> ApiResult<Json<Lease>> {
    let (players, max_players) = clamp_players(body.players, body.max_players);
    let seats = (players, max_players);
    // Only a server seen at a public address can be punched through to (and so listed by it).
    let outside_port = body
        .outside_port
        .filter(|port| *port != 0 && reachability::is_public(ip.0))
        .map(i32::from);
    let held = (license.server_id, body.instance_id);
    let ids = body
        .accounts
        .as_deref()
        .map(|accounts| named_accounts(accounts, max_players));
    let hash = ids.as_deref().map(list_hash);
    let renewed = store::renew(
        &state.db,
        held,
        seats,
        outside_port,
        LEASE_SECONDS,
        hash,
        (PRESENCE_REWRITE_SECONDS, PRESENCE_SEEN_SECONDS),
    )
    .await?;
    let Some((presence_due, relayed)) = renewed else {
        state.leases_known.forget(&held);
        return Err(ApiError::conflict(
            "lease_lost",
            "this server no longer holds the license; start a new session",
        ));
    };
    state.leases_known.mark(held, ());
    reachability::lease_seen(&state);
    if let (true, Some(ids), Some(hash)) = (presence_due, ids, hash) {
        store::record_presence(&state.db, held, &ids, hash).await?;
    }
    if relayed {
        follow_relay(&state, held, body.relay.as_deref()).await?;
    }
    lease(&state, &license, max_players, relayed).await
}

/// A clean shutdown: frees the license at once.
pub async fn release(
    State(state): State<AppState>,
    license: License,
    Json(body): Json<Release>,
) -> ApiResult<StatusCode> {
    store::release(&state.db, license.server_id, body.instance_id).await?;
    state
        .leases_known
        .forget(&(license.server_id, body.instance_id));
    listing::changed(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
