// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Friends: requests, the list with the server each friend plays on, and blocks.
//!
//! A request is a `friendships` row without `accepted_at`; accepting sets it. One row per pair,
//! whoever asked, so two people asking each other at once simply become friends. A block removes
//! the friendship and stops requests both ways; the blocked person is not told.
//!
//! The launcher reaches the same routes under `/launcher/friends` with its token.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::limits::check;
use crate::server_page::Kind;
use crate::session::{MaybeAuth, User};
use crate::state::AppState;

/// Signed in to the portal, or the launcher with its token.
pub struct Me(pub User);

impl FromRequestParts<AppState> for Me {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        if let MaybeAuth(Some(user)) = MaybeAuth::from_request_parts(parts, state).await? {
            return Ok(Me(user));
        }
        crate::routes::launcher::load(&parts.headers, state)
            .await?
            .map(Me)
            .ok_or(ApiError::Unauthorized)
    }
}

/// Friends and requests sent, together.
const MAX_FRIENDS: i64 = 500;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list))
        .route("/requests", post(request))
        .route("/{user}", delete(remove))
        .route("/{user}/accept", post(accept))
        .route("/{user}/block", put(block).delete(unblock))
}

pub const AVATAR_URL: &str = "CASE WHEN u.avatar IS NULL THEN NULL ELSE '/api/v1/public/avatars/' || u.id::text || '/' || u.avatar END";

#[derive(Serialize, sqlx::FromRow)]
pub struct Person {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
}

#[derive(Serialize)]
pub struct Playing {
    pub id: Uuid,
    pub name: String,
    pub icon_url: Option<String>,
}

#[derive(Serialize)]
pub struct Friend {
    #[serde(flatten)]
    pub person: Person,
    /// Has the portal or the launcher open (read this list in the last few minutes), or plays.
    pub online: bool,
    /// On a server now (its heartbeat says so).
    pub playing: bool,
    /// The server, when it is listed; an unlisted one stays private.
    pub server: Option<Playing>,
}

#[derive(Serialize)]
struct Friends {
    friends: Vec<Friend>,
    /// Asking to be friends with you.
    incoming: Vec<Person>,
    /// You asked; they have not answered.
    outgoing: Vec<Person>,
    blocked: Vec<Person>,
}

#[derive(sqlx::FromRow)]
struct FriendRow {
    id: Uuid,
    username: String,
    nickname: String,
    avatar_url: Option<String>,
    online: bool,
    playing: bool,
    server_id: Option<Uuid>,
    server_name: Option<String>,
    server_icon: Option<String>,
}

async fn people(state: &AppState, sql: &str, me: Uuid) -> ApiResult<Vec<Person>> {
    Ok(sqlx::query_as::<_, Person>(sql)
        .bind(me)
        .fetch_all(&state.db)
        .await?)
}

/// How long after it last read its friends list an account still shows as online.
const ONLINE_FOR: &str = "3 minutes";

async fn list(State(state): State<AppState>, Me(me): Me) -> ApiResult<Json<Friends>> {
    // Reading the list is the sign of life: the portal and the launcher read it every 30 s.
    // At most one write a minute per account.
    sqlx::query(
        "UPDATE users SET seen_at = now() \
         WHERE id = $1 AND (seen_at IS NULL OR seen_at < now() - interval '60 seconds')",
    )
    .bind(me.id)
    .execute(&state.db)
    .await?;
    let rows = sqlx::query_as::<_, FriendRow>(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL} AS avatar_url, \
             (p.user_id IS NOT NULL OR coalesce(u.seen_at > now() - interval '{ONLINE_FOR}', false)) AS online, \
             (p.user_id IS NOT NULL) AS playing, \
             CASE WHEN s.listed THEN s.id END AS server_id, \
             CASE WHEN s.listed THEN s.name END AS server_name, \
             CASE WHEN s.listed THEN s.pictures -> 'icon' ->> 'tag' END AS server_icon \
         FROM friendships f \
         JOIN users u ON u.id = CASE WHEN f.requester_id = $1 THEN f.addressee_id ELSE f.requester_id END \
         LEFT JOIN server_presence p ON p.user_id = u.id AND p.seen_at > now() - interval '90 seconds' \
             AND EXISTS (SELECT 1 FROM server_leases l WHERE l.server_id = p.server_id AND l.expires_at > now()) \
         LEFT JOIN servers s ON s.id = p.server_id \
         WHERE (f.requester_id = $1 OR f.addressee_id = $1) AND f.accepted_at IS NOT NULL AND u.disabled_at IS NULL \
         ORDER BY (p.user_id IS NULL), lower(u.nickname), u.username"
    ))
    .bind(me.id)
    .fetch_all(&state.db)
    .await?;
    let friends = rows
        .into_iter()
        .map(|r| Friend {
            server: match (r.server_id, r.server_name) {
                (Some(id), Some(name)) => Some(Playing {
                    id,
                    name,
                    icon_url: r.server_icon.as_deref().map(|tag| Kind::Icon.url(id, tag)),
                }),
                _ => None,
            },
            online: r.online,
            playing: r.playing,
            person: Person {
                id: r.id,
                username: r.username,
                nickname: r.nickname,
                avatar_url: r.avatar_url,
            },
        })
        .collect();
    let person = |join: &str, filter: &str| {
        format!(
            "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL} AS avatar_url FROM {join} \
             WHERE {filter} AND u.disabled_at IS NULL ORDER BY lower(u.nickname)"
        )
    };
    let incoming = people(
        &state,
        &person(
            "friendships f JOIN users u ON u.id = f.requester_id",
            "f.addressee_id = $1 AND f.accepted_at IS NULL",
        ),
        me.id,
    )
    .await?;
    let outgoing = people(
        &state,
        &person(
            "friendships f JOIN users u ON u.id = f.addressee_id",
            "f.requester_id = $1 AND f.accepted_at IS NULL",
        ),
        me.id,
    )
    .await?;
    let blocked = people(
        &state,
        &person(
            "blocks b JOIN users u ON u.id = b.blocked_id",
            "b.blocker_id = $1",
        ),
        me.id,
    )
    .await?;
    Ok(Json(Friends {
        friends,
        incoming,
        outgoing,
        blocked,
    }))
}

#[derive(Deserialize)]
struct NewRequest {
    username: String,
}

#[derive(Serialize)]
struct RequestState {
    /// `requested`: waiting for them. `friends`: they had asked you, so you are friends now.
    status: &'static str,
}

async fn request(
    State(state): State<AppState>,
    Me(me): Me,
    Json(body): Json<NewRequest>,
) -> ApiResult<Json<RequestState>> {
    check(&state.limits.friend_requests, &me.id)?;
    let username = body.username.trim().trim_start_matches('@').to_lowercase();
    let (them, open): (Uuid, bool) = sqlx::query_as(
        "SELECT id, friend_requests = 'everyone' FROM users WHERE username = $1 AND disabled_at IS NULL",
    )
    .bind(&username)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::bad("unknown_player", "no player has that username"))?;
    if them == me.id {
        return Err(ApiError::bad("self", "that is you"));
    }
    let mut tx = state.db.begin().await?;
    // Both people's rows, in a fixed order, so two requests at once cannot pass each other.
    sqlx::query("SELECT id FROM users WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind([me.id, them])
        .execute(&mut *tx)
        .await?;
    let (i_blocked, they_blocked): (bool, bool) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2), \
                EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $2 AND blocked_id = $1)",
    )
    .bind(me.id)
    .bind(them)
    .fetch_one(&mut *tx)
    .await?;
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
    let existing: Option<(Uuid, bool)> = sqlx::query_as(
        "SELECT requester_id, accepted_at IS NOT NULL FROM friendships \
         WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)",
    )
    .bind(me.id)
    .bind(them)
    .fetch_optional(&mut *tx)
    .await?;
    let status = match existing {
        Some((_, true)) => {
            return Err(ApiError::conflict(
                "already_friends",
                "you are already friends",
            ));
        }
        Some((requester, false)) if requester == me.id => "requested",
        Some(_) => {
            sqlx::query("UPDATE friendships SET accepted_at = now() WHERE requester_id = $1 AND addressee_id = $2")
                .bind(them)
                .bind(me.id)
                .execute(&mut *tx)
                .await?;
            "friends"
        }
        None if !open => {
            return Err(ApiError::conflict(
                "not_accepting",
                "this player isn't taking friend requests",
            ));
        }
        None => {
            let count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM friendships WHERE requester_id = $1 OR (addressee_id = $1 AND accepted_at IS NOT NULL)",
            )
            .bind(me.id)
            .fetch_one(&mut *tx)
            .await?;
            if count >= MAX_FRIENDS {
                return Err(ApiError::conflict(
                    "too_many_friends",
                    format!("at most {MAX_FRIENDS} friends and requests"),
                ));
            }
            sqlx::query("INSERT INTO friendships (requester_id, addressee_id) VALUES ($1, $2)")
                .bind(me.id)
                .bind(them)
                .execute(&mut *tx)
                .await?;
            "requested"
        }
    };
    tx.commit().await?;
    Ok(Json(RequestState { status }))
}

async fn accept(
    State(state): State<AppState>,
    Me(me): Me,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let accepted = sqlx::query(
        "UPDATE friendships SET accepted_at = now() WHERE requester_id = $1 AND addressee_id = $2 AND accepted_at IS NULL",
    )
    .bind(them)
    .bind(me.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if accepted == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Unfriends, declines their request or withdraws yours: whatever is between the two of you.
async fn remove(
    State(state): State<AppState>,
    Me(me): Me,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    sqlx::query(
        "DELETE FROM friendships WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)",
    )
    .bind(me.id)
    .bind(them)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn block(
    State(state): State<AppState>,
    Me(me): Me,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if them == me.id {
        return Err(ApiError::bad("self", "that is you"));
    }
    let mut tx = state.db.begin().await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
        .bind(them)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    sqlx::query(
        "DELETE FROM friendships WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)",
    )
    .bind(me.id)
    .bind(them)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(me.id)
    .bind(them)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn unblock(
    State(state): State<AppState>,
    Me(me): Me,
    Path(them): Path<Uuid>,
) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM blocks WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(me.id)
        .bind(them)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
