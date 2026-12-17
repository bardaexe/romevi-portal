// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game server's session handlers.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{Heartbeat, Lease, Release, StartSession};
use super::store::{self, NewLease};
use super::{HEARTBEAT_SECONDS, LEASE_SECONDS};
use crate::features::{listing, reachability};
use crate::identity::License;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::validate;
use crate::state::AppState;

/// The most player slots a server may report.
const MAX_SLOTS: i32 = 1024;
/// The most characters in a session's short fields (version, game mode).
const FIELD_MAX: usize = 32;
/// The most characters in a server's host name.
const HOSTNAME_MAX: usize = 64;

/// The slots the server reports, capped by the plan (no report: the plan's cap), and players
/// within that.
fn clamp_players(players: i32, max: i32, slots: Option<i32>) -> (i32, i32) {
    let cap = slots.unwrap_or(MAX_SLOTS).clamp(0, MAX_SLOTS);
    let max = if max <= 0 { cap } else { max.min(cap) };
    (players.clamp(0, max), max)
}

/// Who a server lets in, as it says (`home`, `friends` or `everyone`), checked.
fn reach(given: Option<&str>) -> ApiResult<Option<String>> {
    match given {
        None => Ok(None),
        Some(reach @ ("home" | "friends" | "everyone")) => Ok(Some(reach.to_owned())),
        Some(_) => Err(ApiError::bad(
            "invalid_reach",
            "reach must be home, friends or everyone",
        )),
    }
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

fn lease(license: &License, max_players: i32) -> Json<Lease> {
    Json(Lease {
        server_id: license.server_id,
        lease_seconds: LEASE_SECONDS,
        heartbeat_seconds: HEARTBEAT_SECONDS,
        max_players,
        owner_id: license.owner_id,
    })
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

/// The lease the session asks for, checked.
fn new_lease(license: &License, ip: ClientIp, body: &StartSession) -> ApiResult<NewLease> {
    if body.port == 0 {
        return Err(ApiError::bad("invalid_port", "the port must be 1 to 65535"));
    }
    let version = short(&body.version, FIELD_MAX)?;
    let key = server_key(body.key.as_deref())?;
    let (players, max_players) = clamp_players(body.players, body.max_players, license.max_slots);
    Ok(NewLease {
        server_id: license.server_id,
        instance_id: body.instance_id,
        address: ip.0.to_string(),
        port: i32::from(body.port),
        hostname: validate::shown(&body.hostname, "invalid_hostname", 0, HOSTNAME_MAX)?,
        game_mode: short(&body.game_mode, FIELD_MAX)?,
        version,
        players,
        max_players,
        seconds: LEASE_SECONDS,
        key,
        reach: reach(body.reach.as_deref())?,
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
    // A new lease reports its players afresh.
    state
        .presence_written
        .forget(&(license.server_id, new.instance_id));
    listing::changed(&state).await;
    // Claimed for a probe above (`probed_at`): check now, so a new server is listed in seconds.
    let due = reachability::Due {
        server_id: license.server_id,
        address: new.address,
        port: new.port,
        version: new.version,
        transport_key: Some(Vec::from(new.key)),
    };
    tokio::spawn(reachability::check(state.clone(), due));
    Ok(lease(&license, new.max_players))
}

pub async fn heartbeat(
    State(state): State<AppState>,
    license: License,
    Json(body): Json<Heartbeat>,
) -> ApiResult<Json<Lease>> {
    let (players, max_players) = clamp_players(body.players, body.max_players, license.max_slots);
    let seats = (players, max_players);
    let reached = store::Reached {
        reach: reach(body.reach.as_deref())?,
        outside_port: body.outside_port.filter(|port| *port != 0).map(i32::from),
    };
    if !store::renew(
        &state.db,
        (license.server_id, body.instance_id),
        seats,
        &reached,
        LEASE_SECONDS,
    )
    .await?
    {
        return Err(ApiError::conflict(
            "lease_lost",
            "this server no longer holds the license; start a new session",
        ));
    }
    if let Some(accounts) = body.accounts {
        // No more than the seats it has; anything that is not an account id is ignored.
        let ids: Vec<Uuid> = accounts
            .iter()
            .filter_map(|address| address.parse().ok())
            .take(usize::try_from(max_players).unwrap_or(0))
            .collect();
        presence(&state, (license.server_id, body.instance_id), ids).await?;
    }
    Ok(lease(&license, max_players))
}

/// Records who plays on the server, unless this lease reported the same players lately: the
/// rows' `seen_at` still renews in time for friends' "playing" (90 s).
async fn presence(state: &AppState, lease: (Uuid, Uuid), mut ids: Vec<Uuid>) -> ApiResult<()> {
    ids.sort_unstable();
    ids.dedup();
    let mut hasher = DefaultHasher::new();
    ids.hash(&mut hasher);
    if !state.presence_written.due(lease, hasher.finish()) {
        return Ok(());
    }
    let written = store::record_presence(&state.db, lease.0, &ids).await;
    if written.is_err() {
        state.presence_written.forget(&lease);
    }
    Ok(written?)
}

/// A clean shutdown: frees the license at once.
pub async fn release(
    State(state): State<AppState>,
    license: License,
    Json(body): Json<Release>,
) -> ApiResult<StatusCode> {
    store::release(&state.db, license.server_id, body.instance_id).await?;
    state
        .presence_written
        .forget(&(license.server_id, body.instance_id));
    listing::changed(&state).await;
    Ok(StatusCode::NO_CONTENT)
}
