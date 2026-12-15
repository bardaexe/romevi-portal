// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Profiles: a person's nickname, picture and when they joined; their about text, the listed
//! servers they run and the assets they made, each shown to whom they chose (`everyone`,
//! `friends`, `nobody`); and, for a signed-in viewer, how the two stand and what they can do
//! (add, message). Someone a person blocked sees every part hidden and can do nothing, and is not
//! told why.

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::server_page::Kind;
use crate::session::{MaybeAuth, role};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/{key}", get(profile))
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    username: String,
    nickname: String,
    avatar_url: Option<String>,
    roles: Vec<String>,
    created_at: OffsetDateTime,
    about: String,
    show_about: String,
    show_servers: String,
    show_assets: String,
    friend_requests: String,
    messages: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct ServerCard {
    id: Uuid,
    name: String,
    description: String,
    region: String,
    online: bool,
    players: Option<i32>,
    max_players: Option<i32>,
    #[serde(skip)]
    icon: Option<String>,
    #[sqlx(skip)]
    icon_url: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct AssetCard {
    id: Uuid,
    name: String,
    description: String,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

#[derive(Serialize, Default)]
struct Relation {
    /// Your own profile.
    me: bool,
    /// `none`, `friends`, `outgoing` (you asked) or `incoming` (they asked).
    friend: &'static str,
    /// You blocked them.
    blocked: bool,
    /// A friend request would be taken.
    can_request: bool,
    /// You can write to them directly.
    can_message: bool,
}

#[derive(Serialize)]
struct Profile {
    id: Uuid,
    username: String,
    nickname: String,
    avatar_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    joined: OffsetDateTime,
    /// ROME VI staff (support).
    staff: bool,
    /// Null: hidden from you. Empty: not written.
    about: Option<String>,
    servers: Option<Vec<ServerCard>>,
    assets: Option<Vec<AssetCard>>,
    /// Null when signed out.
    relation: Option<Relation>,
}

/// Whether a part set to `audience` shows to this viewer.
fn shows(audience: &str, me: bool, friends: bool, blocked_by_them: bool) -> bool {
    if me {
        return true;
    }
    if blocked_by_them {
        return false;
    }
    match audience {
        "everyone" => true,
        "friends" => friends,
        _ => false,
    }
}

/// `key`: a user id or a username (with or without `@`).
async fn profile(
    State(state): State<AppState>,
    MaybeAuth(viewer): MaybeAuth,
    Path(key): Path<String>,
) -> ApiResult<Json<Profile>> {
    let select = format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {}, u.roles, u.created_at, u.about, \
         u.show_about, u.show_servers, u.show_assets, u.friend_requests, u.messages \
         FROM users u WHERE u.disabled_at IS NULL AND ",
        "CASE WHEN u.avatar IS NULL THEN NULL ELSE '/api/v1/public/avatars/' || u.id::text || '/' || u.avatar END AS avatar_url"
    );
    let row = match key.parse::<Uuid>() {
        Ok(id) => {
            sqlx::query_as::<_, Row>(&format!("{select} u.id = $1"))
                .bind(id)
                .fetch_optional(&state.db)
                .await?
        }
        Err(_) => {
            let username = key.trim().trim_start_matches('@').to_lowercase();
            sqlx::query_as::<_, Row>(&format!("{select} u.username = $1"))
                .bind(username)
                .fetch_optional(&state.db)
                .await?
        }
    }
    .ok_or(ApiError::NotFound)?;

    let (me, friend, i_blocked, they_blocked) = match &viewer {
        None => (false, "none", false, false),
        Some(v) if v.id == row.id => (true, "none", false, false),
        Some(v) => {
            let (friend, i_blocked, they_blocked): (String, bool, bool) = sqlx::query_as(
                "SELECT coalesce((SELECT CASE WHEN f.accepted_at IS NOT NULL THEN 'friends' \
                         WHEN f.requester_id = $1 THEN 'outgoing' ELSE 'incoming' END \
                     FROM friendships f WHERE (f.requester_id = $1 AND f.addressee_id = $2) \
                         OR (f.requester_id = $2 AND f.addressee_id = $1)), 'none'), \
                 EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2), \
                 EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $2 AND blocked_id = $1)",
            )
            .bind(v.id)
            .bind(row.id)
            .fetch_one(&state.db)
            .await?;
            let friend = match friend.as_str() {
                "friends" => "friends",
                "outgoing" => "outgoing",
                "incoming" => "incoming",
                _ => "none",
            };
            (false, friend, i_blocked, they_blocked)
        }
    };
    let friends = friend == "friends";
    let show = |audience: &str| shows(audience, me, friends, they_blocked);

    let about = show(&row.show_about).then(|| row.about.clone());
    let servers = if show(&row.show_servers) {
        // Online as in the public list: reachable by players.
        let mut list = sqlx::query_as::<_, ServerCard>(&format!(
            "SELECT s.id, s.name, s.description, s.region, coalesce({LISTED}, false) AS online, \
             CASE WHEN {LISTED} THEN l.players END AS players, \
             CASE WHEN {LISTED} THEN l.max_players END AS max_players, \
             s.pictures -> 'icon' ->> 'tag' AS icon \
             FROM servers s LEFT JOIN server_leases l ON l.server_id = s.id \
             WHERE s.owner_id = $1 AND s.listed \
             ORDER BY coalesce({LISTED}, false) DESC, s.upvotes DESC, s.created_at LIMIT 50",
            LISTED = crate::probe::LISTED
        ))
        .bind(row.id)
        .fetch_all(&state.db)
        .await?;
        for s in &mut list {
            s.icon_url = s.icon.as_deref().map(|tag| Kind::Icon.url(s.id, tag));
        }
        Some(list)
    } else {
        None
    };
    let assets = if show(&row.show_assets) {
        Some(
            sqlx::query_as::<_, AssetCard>(
                "SELECT id, name, description, updated_at FROM assets WHERE owner_id = $1 ORDER BY updated_at DESC LIMIT 50",
            )
            .bind(row.id)
            .fetch_all(&state.db)
            .await?,
        )
    } else {
        None
    };

    let relation = viewer.as_ref().map(|_| {
        let blocked_either = i_blocked || they_blocked;
        Relation {
            me,
            friend,
            blocked: i_blocked,
            can_request: !me
                && !blocked_either
                && (friend == "incoming"
                    || (friend == "none" && row.friend_requests == "everyone")),
            can_message: !me
                && !blocked_either
                && friends
                && row.messages != "nobody"
                && state.chat.is_some(),
        }
    });

    Ok(Json(Profile {
        id: row.id,
        username: row.username,
        nickname: row.nickname,
        avatar_url: row.avatar_url,
        joined: row.created_at,
        staff: row
            .roles
            .iter()
            .any(|r| r == role::SUPPORT || r == role::ADMIN),
        about,
        servers,
        assets,
        relation,
    }))
}

#[cfg(test)]
mod tests {
    use super::shows;

    #[test]
    fn audiences() {
        assert!(shows("everyone", false, false, false));
        assert!(
            !shows("everyone", false, true, true),
            "blocked sees nothing"
        );
        assert!(shows("friends", false, true, false));
        assert!(!shows("friends", false, false, false));
        assert!(!shows("nobody", false, true, false));
        assert!(
            shows("nobody", true, false, false),
            "you always see your own"
        );
    }
}
