// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the server and its keeper call, with the license key.

use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use time::OffsetDateTime;
use uuid::Uuid;

use super::model::{Figures, Hour, Orders};
use super::relay::{Answer, Told};
use super::{HELD, kinds, store};
use crate::identity::License;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// The most hours one request brings: two days the portal was away.
const HOURS_MAX: usize = 50;
/// How far back an hour may be, in hours; and how far a server's clock may be ahead.
const OLDEST: i64 = 72;
const AHEAD: i64 = 1;
const SECONDS_PER_HOUR: i64 = 3600;
/// The largest state a part says of itself, in bytes as JSON.
const STATE_MAX: usize = 8 * 1024;

/// The license, counted against the panel's own limit: an open console asks often.
pub struct PanelLicense(License);

impl FromRequestParts<AppState> for PanelLicense {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let license = License::checked(parts, state, &state.limits.panel_servers).await?;
        Ok(Self(license))
    }
}

/// The orders waiting for this part of the server: at once when there are, else when one comes, or
/// none after [`HELD`].
pub async fn link(
    State(state): State<AppState>,
    PanelLicense(license): PanelLicense,
    Json(mut told): Json<Told>,
) -> ApiResult<Json<Orders>> {
    if told.state.to_string().len() > STATE_MAX {
        return Err(ApiError::TooLarge);
    }
    // Only the rights there are, each once at most.
    let said = std::mem::take(&mut told.rights);
    let there = kinds::RIGHTS.iter().map(|right| (*right).to_owned());
    told.rights = there.filter(|right| said.contains(right)).collect();
    let (server, part) = (license.server_id, told.part);
    let bell = state.panel.listen(server, told);
    let mut closing = state.closing.subscribe();
    let waited = async {
        loop {
            let orders = state.panel.take(server, part);
            if !orders.is_empty() {
                return orders;
            }
            // Rung since the look above: `notify_one` keeps it.
            bell.notified().await;
        }
    };
    let orders = tokio::select! {
        orders = waited => orders,
        () = tokio::time::sleep(HELD) => Vec::new(),
        _ = closing.wait_for(|closing| *closing) => Vec::new(),
    };
    Ok(Json(Orders { orders }))
}

/// What came of an order. One nobody waits for any more is dropped.
pub async fn answer(
    State(state): State<AppState>,
    PanelLicense(license): PanelLicense,
    Json(answer): Json<Answer>,
) -> StatusCode {
    state.panel.answer(license.server_id, answer);
    StatusCode::NO_CONTENT
}

/// The hours a run of the server sums up, kept in place of those it sent before.
pub async fn figures(
    State(state): State<AppState>,
    PanelLicense(license): PanelLicense,
    Json(body): Json<Figures>,
) -> ApiResult<StatusCode> {
    let now = OffsetDateTime::now_utc().unix_timestamp() / SECONDS_PER_HOUR;
    if body.hours.len() > HOURS_MAX || !body.hours.iter().all(sound) {
        return Err(ApiError::bad("invalid_figures", "these are no hourly sums"));
    }
    let recent = |hour: &&Hour| (now - OLDEST..=now + AHEAD).contains(&hour.hour);
    for hour in body.hours.iter().filter(recent) {
        keep(&state, license.server_id, body.run, hour).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn keep(state: &AppState, server: Uuid, run: Uuid, hour: &Hour) -> ApiResult<()> {
    Ok(store::keep(&state.db, server, run, hour).await?)
}

/// Whether every sum is one: none is negative, and an hour has 3600 seconds and a little.
fn sound(hour: &Hour) -> bool {
    let small = [
        hour.seconds,
        hour.players_max,
        hour.joined,
        hour.left_quit,
        hour.left_crashed,
        hour.left_launcher,
        hour.left_lost,
        hour.crashes,
    ];
    let large = [
        hour.player_seconds,
        hour.answers,
        hour.answer_micros,
        hour.script_millis,
        hour.memory_max,
    ];
    small.iter().all(|sum| *sum >= 0)
        && large.iter().all(|sum| *sum >= 0)
        && i64::from(hour.seconds) <= 2 * SECONDS_PER_HOUR
}
