// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The punch handlers.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use tokio::time::Instant;

use super::model::{AskPunch, Punch, PunchAsked, Punches, Wait};
use super::{MAX_WAIT, MAX_WAITING_PUNCHES, PUNCH_SECONDS, PUNCHES_PER_ANSWER, RECHECK, store};
use crate::features::{hosting, reachability};
use crate::identity::{LauncherAuth, License};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::state::AppState;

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

/// Takes the server's waiting punches, waiting for the bell until `deadline`. The database is
/// read only when a punch may be waiting (`Waiters::must_take`): one was
/// announced, the notification connection is new, or notifications do not arrive (then every
/// [`RECHECK`]). The bell is also looked at every [`RECHECK`] without a read, so a request
/// notices when notifications stop.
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
        let live = state.notices.live();
        if state
            .punch_waiters
            .must_take(server, live, state.notices.connections())
        {
            let taken = store::take_punches(&state.db, server, PUNCHES_PER_ANSWER).await?;
            if taken.len() >= usize::try_from(PUNCHES_PER_ANSWER).unwrap_or(usize::MAX) {
                // A full answer: more may wait, so the next request reads again.
                state.punch_waiters.ring(server);
            }
            if !taken.is_empty() {
                return Ok(taken);
            }
        }
        let now = Instant::now();
        if now >= deadline {
            return Ok(Vec::new());
        }
        let _ = tokio::time::timeout(RECHECK.min(deadline - now), rung).await;
    }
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

/// Asks a server in the public list to knock on the player's address.
pub async fn punch(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<AskPunch>,
) -> ApiResult<(StatusCode, Json<PunchAsked>)> {
    check(&state.limits.punches, &user.id)?;
    let address = knockable(&body.address, ip.0)?;
    if !store::listed(&state.db, body.server_id).await? {
        return Err(ApiError::refused(
            "not_listed",
            "this server is not in the server list right now",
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
