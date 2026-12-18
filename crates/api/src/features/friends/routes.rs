// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The friends handlers.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use sqlx::PgConnection;
use uuid::Uuid;

use super::model::{
    Friend, FriendRow, Friends, ListRow, NewRequest, Person, Playing, RequestState,
};
use super::store;
use crate::features::listing::Kind;
use crate::identity::Viewer;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// Friends and requests sent, together.
const MAX_FRIENDS: i64 = 500;

impl From<FriendRow> for Person {
    fn from(row: FriendRow) -> Self {
        Person {
            id: row.id,
            username: row.username,
            nickname: row.nickname,
            avatar_url: row.avatar_url,
        }
    }
}

impl From<FriendRow> for Friend {
    fn from(row: FriendRow) -> Self {
        let server = match (row.server_id, row.server_name) {
            (Some(id), Some(name)) => Some(Playing {
                id,
                name,
                icon_url: row
                    .server_icon
                    .as_deref()
                    .map(|tag| Kind::Icon.url(id, tag)),
            }),
            _ => None,
        };
        Friend {
            server,
            online: row.online,
            playing: row.playing,
            person: Person {
                id: row.id,
                username: row.username,
                nickname: row.nickname,
                avatar_url: row.avatar_url,
            },
        }
    }
}

pub async fn list(State(state): State<AppState>, Viewer(me): Viewer) -> ApiResult<Json<Friends>> {
    // One statement: every list, and the sign of life (the portal and the launcher read it every
    // 30 s; it is written at most once a minute).
    let (mut friends, mut incoming, mut outgoing, mut blocked) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for ListRow { list, row } in store::lists(&state.db, me.id).await? {
        match list.as_str() {
            "friends" => friends.push(Friend::from(row)),
            "incoming" => incoming.push(Person::from(row)),
            "outgoing" => outgoing.push(Person::from(row)),
            _ => blocked.push(Person::from(row)),
        }
    }
    Ok(Json(Friends {
        friends,
        incoming,
        outgoing,
        blocked,
    }))
}

/// Inside the pair's lock: refused when either blocked the other.
async fn check_blocks(tx: &mut PgConnection, me: Uuid, them: Uuid) -> ApiResult<()> {
    let (i_blocked, they_blocked) = store::blocks(tx, me, them).await?;
    if i_blocked {
        return Err(ApiError::conflict(
            "blocked",
            "you blocked this player; unblock them first",
        ));
    }
    if they_blocked {
        return Err(ApiError::conflict(
            "cannot_add",
            "you can't add this player",
        ));
    }
    Ok(())
}

/// A new request, within the limit.
async fn ask(tx: &mut PgConnection, me: Uuid, them: Uuid) -> ApiResult<&'static str> {
    if store::count(tx, me).await? >= MAX_FRIENDS {
        return Err(ApiError::conflict(
            "too_many_friends",
            format!("at most {MAX_FRIENDS} friends and requests"),
        ));
    }
    store::insert_request(tx, me, them).await?;
    Ok("requested")
}

/// What a request does, given what is already between the two.
async fn befriend(
    tx: &mut PgConnection,
    me: Uuid,
    them: Uuid,
    open: bool,
) -> ApiResult<&'static str> {
    match store::between(tx, me, them).await? {
        Some((_, true)) => Err(ApiError::conflict(
            "already_friends",
            "you are already friends",
        )),
        Some((requester, false)) if requester == me => Ok("requested"),
        Some(_) => {
            store::accept(tx, them, me).await?;
            Ok("friends")
        }
        None if !open => Err(ApiError::conflict(
            "not_accepting",
            "this player isn't taking friend requests",
        )),
        None => ask(tx, me, them).await,
    }
}

pub async fn request(
    State(state): State<AppState>,
    Viewer(me): Viewer,
    Json(body): Json<NewRequest>,
) -> ApiResult<Json<RequestState>> {
    check(&state.limits.friend_requests, &me.id)?;
    let username = body.username.trim().trim_start_matches('@').to_lowercase();
    let (them, open) = store::by_username(&state.db, &username)
        .await?
        .ok_or_else(|| ApiError::bad("unknown_player", "no player has that username"))?;
    if them == me.id {
        return Err(ApiError::bad("self", "that is you"));
    }
    let mut tx = state.db.begin().await?;
    store::lock_pair(&mut tx, me.id, them).await?;
    check_blocks(&mut tx, me.id, them).await?;
    let status = befriend(&mut tx, me.id, them, open).await?;
    tx.commit().await?;
    Ok(Json(RequestState { status }))
}

pub async fn accept(
    State(state): State<AppState>,
    Viewer(me): Viewer,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut connection = state.db.acquire().await?;
    if !store::accept(&mut connection, them, me.id).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Unfriends, declines their request or withdraws yours: whatever is between the two of you.
pub async fn remove(
    State(state): State<AppState>,
    Viewer(me): Viewer,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let mut connection = state.db.acquire().await?;
    store::remove(&mut connection, me.id, them).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn block(
    State(state): State<AppState>,
    Viewer(me): Viewer,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if them == me.id {
        return Err(ApiError::bad("self", "that is you"));
    }
    if !store::block(&state.db, me.id, them).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn unblock(
    State(state): State<AppState>,
    Viewer(me): Viewer,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    store::unblock(&state.db, me.id, them).await?;
    Ok(StatusCode::NO_CONTENT)
}
