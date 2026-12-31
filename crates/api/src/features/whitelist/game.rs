// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the server calls, with its license key: taking the list, and changing it from its console.

use axum::Json;
use axum::extract::State;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::model::{About, Change, Set, Taken};
use super::{PLAYERS_MAX, routes, store};
use crate::features::panel;
use crate::identity::License;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// What the panel's log puts before an action of the server's console.
const CONSOLE: &str = "console:";

pub async fn take(State(state): State<AppState>, license: License) -> ApiResult<Json<Taken>> {
    whole(&state, license.server_id).await
}

/// The list as it is now, counted as taken. Its revision is read first: a change between the two
/// makes the list newer than it says, never older.
async fn whole(state: &AppState, server: Uuid) -> ApiResult<Json<Taken>> {
    let now = store::state(&state.db, server).await?;
    let (enabled, revision, message) = now
        .map(|now| (now.enabled, now.revision, now.message))
        .unwrap_or_default();
    let taken = Taken {
        enabled,
        message,
        staff: store::staff(&state.db, server).await?,
        players: store::allowed(&state.db, server).await?,
        revision,
    };
    store::taken(&state.db, server, &taken.revision).await?;
    Ok(Json(taken))
}

/// A change from the console, answered with the list it made.
pub async fn change(
    State(state): State<AppState>,
    license: License,
    Json(change): Json<Change>,
) -> ApiResult<Json<Taken>> {
    let server = license.server_id;
    let (action, target) = match change {
        Change::On => (switch(&state, server, true).await?, String::new()),
        Change::Off => (switch(&state, server, false).await?, String::new()),
        Change::Add { name, seconds } => {
            let (user, name) = account(&state, name).await?;
            let about = About {
                note: String::new(),
                ends_at: seconds.map(from_now).transpose()?,
            };
            let added = store::add(&state.db, server, &[user], &about, None, PLAYERS_MAX).await?;
            match added {
                None => return Err(routes::full()),
                // There already: this end counts now.
                Some(0) => {
                    store::change(&state.db, server, user, None, about.ends_at).await?;
                }
                Some(_) => {}
            }
            ("whitelist.add", name)
        }
        Change::Remove { name } => {
            let (user, _) = account(&state, name).await?;
            let removed = store::remove(&state.db, server, user).await?;
            let name = removed
                .ok_or_else(|| ApiError::bad("not_on_it", "that player is not on the whitelist"))?;
            ("whitelist.remove", name)
        }
    };
    panel::log_done(&state, server, None, &format!("{CONSOLE}{action}"), &target).await?;
    whole(&state, server).await
}

/// The end of a place that lasts `seconds` from now.
fn from_now(seconds: i64) -> ApiResult<OffsetDateTime> {
    OffsetDateTime::now_utc()
        .checked_add(Duration::seconds(seconds))
        .filter(|_| seconds > 0)
        .ok_or_else(|| ApiError::bad("invalid_end", "that is no length of time"))
}

async fn switch(state: &AppState, server: Uuid, on: bool) -> ApiResult<&'static str> {
    let set = Set {
        enabled: Some(on),
        message: None,
    };
    store::set(&state.db, server, &set).await?;
    Ok(routes::switched(on))
}

/// The one account called `name`, or with that id.
async fn account(state: &AppState, name: String) -> ApiResult<(Uuid, String)> {
    let found = store::accounts(&state.db, &[name]).await?;
    found
        .into_iter()
        .next()
        .ok_or_else(|| ApiError::bad("no_such_account", "there is no account with that name"))
}
