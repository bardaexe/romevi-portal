// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the browser calls: the list, and changing it.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::model::{About, Add, Added, Look, Remove, Removed, Set, Shown};
use super::{PLAYERS_MAX, store};
use crate::features::panel::{self, Access};
use crate::identity::{Auth, User};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

/// The panel's right that manages the list.
const RIGHT: &str = "whitelist";
/// The order that tells the server to take the list anew.
const LOOK: &str = "whitelist.look";
/// The players one page of the list has.
const PAGE: i64 = 50;
/// The most characters of a note.
const NOTE_MAX: usize = 200;
/// The most bytes of the words a refused player reads: what a game shows (`MAX_TEXT` in
/// romevi-session).
const MESSAGE_MAX: usize = 256;
/// The most names one request adds.
const NAMES_MAX: usize = 500;
/// The names a line of the log has before it only counts them.
const LOGGED_NAMES: usize = 5;

pub async fn show(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Query(look): Query<Look>,
) -> ApiResult<Json<Shown>> {
    panel::access(&state, id, user.id).await?.require(RIGHT)?;
    let like = validate::like(look.q.as_deref());
    let offset = look.offset.max(0);
    let (total, players) = store::players(&state.db, id, like.as_deref(), offset, PAGE).await?;
    let now = store::state(&state.db, id).await?;
    Ok(Json(Shown {
        enabled: now.as_ref().is_some_and(|now| now.enabled),
        locked: now.as_ref().is_some_and(|now| now.locked),
        // Nothing to take is taken.
        taken: now
            .as_ref()
            .is_none_or(|now| now.taken.as_ref() == Some(&now.revision)),
        known: now.as_ref().is_some_and(|now| now.taken.is_some()),
        message: now.map(|now| now.message).unwrap_or_default(),
        total,
        players,
    }))
}

/// `user`'s access to `server` when they may change its list now.
async fn may_change(state: &AppState, server: Uuid, user: &User) -> ApiResult<Access> {
    check(&state.limits.panel_orders, &user.id)?;
    let access = panel::access(state, server, user.id).await?;
    access.require(RIGHT)?;
    user.require_trusted()?;
    if store::state(&state.db, server)
        .await?
        .is_some_and(|now| now.locked)
    {
        return Err(ApiError::refused(
            "whitelist_locked",
            "this server's server.toml does not let the portal change its whitelist",
        ));
    }
    Ok(access)
}

/// Tells the server to take the list now, and to remove `kick` from the game if the list keeps
/// them out: whether it did. One that is away takes the list when it is back.
async fn ring(
    state: &AppState,
    server: Uuid,
    user: &User,
    access: Access,
    kick: Option<Uuid>,
) -> bool {
    let give = panel::Give {
        kind: LOOK.to_owned(),
        args: json!({ "kick": kick }),
    };
    let answer = panel::carry(state, server, user, access, give).await;
    answer.is_ok_and(|answer| answer["result"]["kicked"] == true)
}

pub async fn set(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(mut set): Json<Set>,
) -> ApiResult<StatusCode> {
    let access = may_change(&state, id, &user).await?;
    if let Some(message) = &mut set.message {
        *message = validate::shown(message, "invalid_message", 0, MESSAGE_MAX)?;
        if message.len() > MESSAGE_MAX {
            return Err(ApiError::bad("invalid_message", "the words are too long"));
        }
    }
    store::set(&state.db, id, &set).await?;
    let action = set.enabled.map_or("whitelist.message", switched);
    panel::log_done(&state, id, Some(user.id), action, "").await?;
    ring(&state, id, &user, access, None).await;
    Ok(StatusCode::NO_CONTENT)
}

/// What the log calls switching the whitelist.
pub fn switched(on: bool) -> &'static str {
    if on { "whitelist.on" } else { "whitelist.off" }
}

pub async fn add(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Add>,
) -> ApiResult<Json<Added>> {
    // Looking for names is what this could be misused for.
    check(&state.limits.friend_requests, &user.id)?;
    let access = may_change(&state, id, &user).await?;
    let about = checked(body.about)?;
    if body.names.is_empty() || body.names.len() > NAMES_MAX {
        return Err(ApiError::bad(
            "invalid_names",
            format!("1 to {NAMES_MAX} players at a time"),
        ));
    }
    let found = store::accounts(&state.db, &body.names).await?;
    let is_known = |name: &String| {
        found.iter().any(|(id, username)| {
            username.eq_ignore_ascii_case(name) || id.to_string().eq_ignore_ascii_case(name)
        })
    };
    let unknown = body
        .names
        .iter()
        .filter(|name| !is_known(name))
        .cloned()
        .collect();
    if found.is_empty() {
        return Ok(Json(Added {
            added: 0,
            already: 0,
            unknown,
        }));
    }
    let (users, names): (Vec<Uuid>, Vec<String>) = found.into_iter().unzip();
    let added = store::add(&state.db, id, &users, &about, Some(user.id), PLAYERS_MAX)
        .await?
        .ok_or_else(full)?;
    panel::log_done(&state, id, Some(user.id), "whitelist.add", &listed(&names)).await?;
    ring(&state, id, &user, access, None).await;
    Ok(Json(Added {
        added,
        already: users.len() - added,
        unknown,
    }))
}

pub async fn change(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, player)): Path<(Uuid, Uuid)>,
    Json(about): Json<About>,
) -> ApiResult<StatusCode> {
    let access = may_change(&state, id, &user).await?;
    let about = checked(about)?;
    let name = store::change(&state.db, id, player, Some(&about.note), about.ends_at)
        .await?
        .ok_or(ApiError::NotFound)?;
    panel::log_done(&state, id, Some(user.id), "whitelist.change", &name).await?;
    ring(&state, id, &user, access, None).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, player)): Path<(Uuid, Uuid)>,
    Query(how): Query<Remove>,
) -> ApiResult<Json<Removed>> {
    let access = may_change(&state, id, &user).await?;
    let name = store::remove(&state.db, id, player)
        .await?
        .ok_or(ApiError::NotFound)?;
    let action = if how.kick {
        "whitelist.kick"
    } else {
        "whitelist.remove"
    };
    panel::log_done(&state, id, Some(user.id), action, &name).await?;
    let kicked = ring(&state, id, &user, access, how.kick.then_some(player)).await;
    Ok(Json(Removed { kicked }))
}

fn checked(about: About) -> ApiResult<About> {
    Ok(About {
        note: validate::shown(&about.note, "invalid_note", 0, NOTE_MAX)?,
        ends_at: in_future(about.ends_at)?,
    })
}

/// An end that is still to come, or none.
fn in_future(end: Option<OffsetDateTime>) -> ApiResult<Option<OffsetDateTime>> {
    match end {
        Some(end) if end <= OffsetDateTime::now_utc() => {
            Err(ApiError::bad("invalid_end", "that end has passed already"))
        }
        end => Ok(end),
    }
}

pub fn full() -> ApiError {
    ApiError::conflict(
        "whitelist_full",
        format!("a whitelist has at most {PLAYERS_MAX} players"),
    )
}

/// The names as the log has them: a few, then how many more.
fn listed(names: &[String]) -> String {
    let some = names.iter().take(LOGGED_NAMES).cloned().collect::<Vec<_>>();
    match names.len().saturating_sub(LOGGED_NAMES) {
        0 => some.join(", "),
        more => format!("{} and {more} more", some.join(", ")),
    }
}
