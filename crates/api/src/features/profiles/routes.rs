// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The profile handler.

use axum::Json;
use axum::extract::{Path, State};
use uuid::Uuid;

use super::model::{Profile, Relation, Row, ServerCard, Standing};
use super::store::{self, Key};
use crate::features::listing::Kind;
use crate::identity::{LauncherAuth, MaybeAuth, User, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Whether a part set to `audience` shows to this viewer.
pub(super) fn shows(audience: &str, me: bool, friends: bool, blocked_by_them: bool) -> bool {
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

fn key(text: &str) -> Key {
    match text.parse::<Uuid>() {
        Ok(id) => Key::Id(id),
        Err(_) => Key::Username(text.trim().trim_start_matches('@').to_lowercase()),
    }
}

async fn standing(state: &AppState, viewer: Option<&User>, them: Uuid) -> ApiResult<Standing> {
    let standing = match viewer {
        None => Standing {
            me: false,
            friend: "none",
            i_blocked: false,
            they_blocked: false,
        },
        Some(viewer) if viewer.id == them => Standing {
            me: true,
            friend: "none",
            i_blocked: false,
            they_blocked: false,
        },
        Some(viewer) => {
            let (friend, i_blocked, they_blocked) =
                store::standing(&state.db, viewer.id, them).await?;
            let friend = match friend.as_str() {
                "friends" => "friends",
                "outgoing" => "outgoing",
                "incoming" => "incoming",
                _ => "none",
            };
            Standing {
                me: false,
                friend,
                i_blocked,
                they_blocked,
            }
        }
    };
    Ok(standing)
}

fn relation(state: &AppState, row: &Row, standing: &Standing) -> Relation {
    let blocked_either = standing.i_blocked || standing.they_blocked;
    let open = !standing.me && !blocked_either;
    Relation {
        me: standing.me,
        friend: standing.friend,
        blocked: standing.i_blocked,
        can_request: open
            && (standing.friend == "incoming"
                || (standing.friend == "none" && row.friend_requests == "everyone")),
        can_message: open
            && standing.friend == "friends"
            && row.messages != "nobody"
            && state.chat.is_some(),
    }
}

/// The person's servers, each with its icon's address.
async fn servers_with_icons(state: &AppState, owner: Uuid) -> ApiResult<Vec<ServerCard>> {
    let mut list = store::servers(&state.db, owner).await?;
    for summary in &mut list {
        summary.icon_url = summary
            .icon
            .as_deref()
            .map(|tag| Kind::Icon.url(summary.id, tag));
    }
    Ok(list)
}

/// Hosted assets are for ROME VI developers for now: only a developer sees a profile's list.
fn sees_assets(viewer: Option<&User>) -> bool {
    viewer.is_some_and(|viewer| viewer.has_role(role::DEVELOPER))
}

/// `key`: a user id or a username (with or without `@`).
pub async fn profile(
    State(state): State<AppState>,
    MaybeAuth(viewer): MaybeAuth,
    Path(text): Path<String>,
) -> ApiResult<Json<Profile>> {
    seen_by(&state, viewer, &text).await
}

/// `GET /launcher/users/{key}`: as `GET /users/{key}`, for the launcher's player.
pub async fn launcher_profile(
    State(state): State<AppState>,
    LauncherAuth(viewer): LauncherAuth,
    Path(text): Path<String>,
) -> ApiResult<Json<Profile>> {
    seen_by(&state, Some(viewer), &text).await
}

/// The profile of `text` (an id or a username) as `viewer` may see it.
async fn seen_by(state: &AppState, viewer: Option<User>, text: &str) -> ApiResult<Json<Profile>> {
    let row = store::person(&state.db, key(text))
        .await?
        .ok_or(ApiError::NotFound)?;
    // The viewer's standing and the lists that could be shown, read together; a list is kept
    // only once the standing says it shows.
    let me = viewer.as_ref().is_some_and(|viewer| viewer.id == row.id);
    let could_show = |audience: &str| {
        me || audience == "everyone" || (audience == "friends" && viewer.is_some())
    };
    let servers = async {
        if !could_show(&row.show_servers) {
            return Ok(None);
        }
        Ok::<_, ApiError>(Some(servers_with_icons(state, row.id).await?))
    };
    let assets = async {
        if !sees_assets(viewer.as_ref()) || !could_show(&row.show_assets) {
            return Ok(None);
        }
        Ok::<_, ApiError>(Some(store::assets(&state.db, row.id).await?))
    };
    let (standing, servers, assets) =
        tokio::try_join!(standing(state, viewer.as_ref(), row.id), servers, assets)?;
    let show = |audience: &str| {
        shows(
            audience,
            standing.me,
            standing.friend == "friends",
            standing.they_blocked,
        )
    };
    let about = show(&row.show_about).then(|| row.about.clone());
    let servers = servers.filter(|_| show(&row.show_servers));
    let assets = assets.filter(|_| show(&row.show_assets));
    let relation = viewer.as_ref().map(|_| relation(state, &row, &standing));
    let staff = row
        .roles
        .iter()
        .any(|role| role == role::SUPPORT || role == role::ADMIN);
    Ok(Json(Profile {
        id: row.id,
        username: row.username,
        nickname: row.nickname,
        avatar_url: row.avatar_url,
        joined: row.created_at,
        staff,
        about,
        servers,
        assets,
        relation,
    }))
}
