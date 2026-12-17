// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The invite and punch handlers.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use tokio::time::Instant;

use super::model::{
    AskPunch, CreateInvite, Invite, Invited, Punch, PunchAsked, Punches, ResolveInvite,
    RevokeInvites, Revoked, Wait,
};
use super::{
    DEFAULT_HOURS, GRANT_SECONDS, MAX_HOURS, MAX_LIVE_INVITES, MAX_WAIT, MAX_WAITING_PUNCHES,
    PUNCH_SECONDS, PUNCHES_PER_ANSWER, RECHECK, STUN, code, store,
};
use crate::features::{hosting, reachability};
use crate::identity::{LauncherAuth, License};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::state::AppState;

/// The server holds its lease and lets invited players in.
async fn invites_open(state: &AppState, license: &License, instance: uuid::Uuid) -> ApiResult<()> {
    hosting::require_lease(state, license.server_id, instance).await?;
    match store::reach(&state.db, license.server_id).await?.as_deref() {
        Some("home") => Err(ApiError::refused(
            "reach_home",
            "this server lets in its own network only (sv_reach home): it has no invites",
        )),
        _ => Ok(()),
    }
}

/// A new invite code for the server.
pub async fn create(
    State(state): State<AppState>,
    license: License,
    Json(body): Json<CreateInvite>,
) -> ApiResult<(StatusCode, Json<Invite>)> {
    let hours = body.hours.unwrap_or(DEFAULT_HOURS);
    if !(1..=MAX_HOURS).contains(&hours) {
        return Err(ApiError::bad(
            "invalid_hours",
            format!("an invite lasts 1 to {MAX_HOURS} hours"),
        ));
    }
    invites_open(&state, &license, body.instance_id).await?;
    let (code, hash) = code::new();
    let made = store::create(&state.db, license.server_id, &hash, hours, MAX_LIVE_INVITES).await?;
    let expires_at = made.ok_or_else(|| {
        ApiError::conflict(
            "too_many_invites",
            format!("a server has at most {MAX_LIVE_INVITES} live codes; end them with uninvite"),
        )
    })?;
    Ok((StatusCode::CREATED, Json(Invite { code, expires_at })))
}

/// Ends every code of the server.
pub async fn revoke(
    State(state): State<AppState>,
    license: License,
    Json(body): Json<RevokeInvites>,
) -> ApiResult<Json<Revoked>> {
    hosting::require_lease(&state, license.server_id, body.instance_id).await?;
    let revoked = store::revoke(&state.db, license.server_id).await?;
    Ok(Json(Revoked { revoked }))
}

/// The punches waiting for the server: at once when there are, else when one comes, or empty
/// after `wait` seconds.
pub async fn punches(
    State(state): State<AppState>,
    license: License,
    headers: HeaderMap,
    Query(query): Query<Wait>,
) -> ApiResult<Json<Punches>> {
    let instance = hosting::instance_header(&headers)?;
    hosting::require_lease(&state, license.server_id, instance).await?;
    let wait = Duration::from_secs(query.wait.unwrap_or(0)).min(MAX_WAIT);
    let bell = state.punch_waiters.listen(license.server_id);
    let taken = wait_for_punches(&state, license.server_id, &bell, Instant::now() + wait).await;
    state.punch_waiters.done(bell);
    let punches = taken?
        .into_iter()
        .filter_map(|(id, ip, port)| {
            let ip: IpAddr = ip.parse().ok()?;
            let port = u16::try_from(port).ok()?;
            Some(Punch {
                id,
                address: SocketAddr::new(ip, port).to_string(),
            })
        })
        .collect();
    Ok(Json(Punches { punches }))
}

/// Takes the server's waiting punches, waiting for the bell (or [`RECHECK`]) until `deadline`.
async fn wait_for_punches(
    state: &AppState,
    server: uuid::Uuid,
    bell: &tokio::sync::Notify,
    deadline: Instant,
) -> ApiResult<Vec<(uuid::Uuid, String, i32)>> {
    loop {
        // Listening before reading: a punch made between the two still rings.
        let rung = bell.notified();
        tokio::pin!(rung);
        rung.as_mut().enable();
        let taken = store::take_punches(&state.db, server, PUNCHES_PER_ANSWER).await?;
        let now = Instant::now();
        if !taken.is_empty() || now >= deadline {
            return Ok(taken);
        }
        let _ = tokio::time::timeout(RECHECK.min(deadline - now), rung).await;
    }
}

/// The server an invite code leads to; the player may then ask it for punches.
pub async fn resolve(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<ResolveInvite>,
) -> ApiResult<Json<Invited>> {
    check(&state.limits.invite_tries, &ip.0)?;
    check(&state.limits.invite_tries_by_player, &user.id)?;
    let plain = code::read(&body.code).ok_or(ApiError::NotFound)?;
    let found = store::find(&state.db, &code::hash(&plain))
        .await?
        .ok_or(ApiError::NotFound)?;
    store::grant(&state.db, user.id, found.server_id, GRANT_SECONDS).await?;
    let punch = !found.reached;
    // Behind a router, the port it gives the server's socket outside; else the server's own.
    let port = match (punch, found.outside_port) {
        (true, Some(outside)) => outside,
        _ => found.port,
    };
    Ok(Json(Invited {
        server_id: found.server_id,
        name: found.name,
        address: found.address,
        port: u16::try_from(port).map_err(|_| ApiError::NotFound)?,
        punch,
        key: found.key,
        stun: STUN.to_vec(),
        expires_at: found.expires_at,
    }))
}

/// The address a player's game asks to be knocked on, checked: public, a real port, and the
/// address the request came from when it is the same family.
fn knockable(given: &str, from: IpAddr) -> ApiResult<SocketAddr> {
    let refused = || {
        ApiError::bad(
            "invalid_address",
            "the address must be where your game is seen outside (ip:port)",
        )
    };
    let address: SocketAddr = given.trim().parse().map_err(|_| refused())?;
    let ip = address.ip().to_canonical();
    let from = from.to_canonical();
    let same_family = ip.is_ipv4() == from.is_ipv4();
    if address.port() == 0 || !reachability::is_public(ip) || (same_family && ip != from) {
        return Err(refused());
    }
    Ok(SocketAddr::new(ip, address.port()))
}

/// Asks a server the player was invited to to knock on the player's address.
pub async fn punch(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<AskPunch>,
) -> ApiResult<(StatusCode, Json<PunchAsked>)> {
    check(&state.limits.punches, &user.id)?;
    let address = knockable(&body.address, ip.0)?;
    if !store::granted(&state.db, user.id, body.server_id).await? {
        return Err(ApiError::refused(
            "not_invited",
            "join this server with an invite code first",
        ));
    }
    let ip = address.ip().to_string();
    let port = i32::from(address.port());
    let added = store::add_punch(
        &state.db,
        (body.server_id, user.id),
        (&ip, port),
        PUNCH_SECONDS,
        MAX_WAITING_PUNCHES,
    )
    .await?;
    let punch_id = added.ok_or(ApiError::RateLimited)?;
    state.punch_waiters.ring(body.server_id);
    Ok((StatusCode::ACCEPTED, Json(PunchAsked { punch_id })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_player_s_own_public_address_is_knocked_on() {
        let from: IpAddr = "93.184.216.34".parse().unwrap();
        assert_eq!(
            knockable("93.184.216.34:51000", from).unwrap().to_string(),
            "93.184.216.34:51000"
        );
        for refused in [
            "93.184.216.35:51000",
            "93.184.216.34:0",
            "192.168.1.5:51000",
            "127.0.0.1:51000",
            "nonsense",
        ] {
            assert!(knockable(refused, from).is_err(), "{refused}");
        }
        // Another family than the request's: public is enough.
        assert!(knockable("[2a00:1450:4001:800::200e]:51000", from).is_ok());
        assert!(knockable("[fe80::1]:51000", from).is_err());
        let mapped: IpAddr = "::ffff:93.184.216.34".parse().unwrap();
        assert!(knockable("93.184.216.34:51000", mapped).is_ok());
    }
}
