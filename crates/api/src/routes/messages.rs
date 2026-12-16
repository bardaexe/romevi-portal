// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Conversations: direct messages between two friends, and groups whose owner adds their
//! friends. See [`crate::chat`]: the rows here say who may read and write, every change and
//! message goes through these routes, and Stream keeps the messages and carries them to open pages.
//!
//! - Writing to someone directly needs you to be friends, neither to have blocked the other, and
//!   them to take messages (their privacy setting). Checked on every message, so unfriending or a
//!   block stops a conversation at once; what was said stays readable.
//! - Only friends who take messages can be added to a group, by its owner. Anyone may leave; an
//!   owner who leaves hands the group to whoever joined first.

use std::collections::BTreeSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::chat::{CHANNEL_TYPE, Chat, MAX_MESSAGE, chat_users};
use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::routes::friends::{AVATAR_URL, Person};
use crate::state::AppState;

/// People in one group, its owner included.
pub const MAX_GROUP: usize = 25;
/// Groups one person owns.
const MAX_OWNED_GROUPS: i64 = 20;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/token", get(token))
        .route("/direct", post(direct))
        .route("/groups", post(new_group))
        .route("/groups/{id}", patch(rename).delete(delete_group))
        .route("/groups/{id}/members", post(add_members))
        .route("/groups/{id}/members/{user}", delete(remove_member))
        .route("/conversations/{id}", get(one))
        .route("/conversations/{id}/messages", post(send))
        .route("/conversations/{id}/read", post(read))
}

fn chat(state: &AppState) -> ApiResult<&Chat> {
    state.chat.as_ref().ok_or(ApiError::Unavailable("messages"))
}

#[derive(Serialize)]
struct Token {
    api_key: String,
    user_id: Uuid,
    token: String,
    /// Unix seconds; ask again before then.
    expires: i64,
    channel_type: &'static str,
}

/// The browser's key to Stream: it reads the conversations this person is in, and receives
/// their live updates (new messages, `ticket_updated`).
async fn token(State(state): State<AppState>, Auth(me): Auth) -> ApiResult<Json<Token>> {
    let chat = chat(&state)?;
    if chat.first_time(me.id) {
        chat.upsert_users(chat_users(&state, &[me.id]).await?)
            .await?;
    }
    let (token, expires) = chat.user_token(me.id);
    Ok(Json(Token {
        api_key: chat.api_key().to_owned(),
        user_id: me.id,
        token,
        expires,
        channel_type: CHANNEL_TYPE,
    }))
}

#[derive(sqlx::FromRow)]
struct Standing {
    nickname: String,
    friends: bool,
    blocked: bool,
    open: bool,
}

/// How `me` stands with each of `them`: friends, a block either way, whether they take messages.
/// Someone unknown or disabled is missing from the answer.
async fn standing(state: &AppState, me: Uuid, them: &[Uuid]) -> ApiResult<Vec<Standing>> {
    Ok(sqlx::query_as::<_, Standing>(
        "SELECT u.id, u.nickname, \
             EXISTS (SELECT 1 FROM friendships f WHERE f.accepted_at IS NOT NULL AND \
                 ((f.requester_id = $1 AND f.addressee_id = u.id) OR (f.requester_id = u.id AND f.addressee_id = $1))) AS friends, \
             EXISTS (SELECT 1 FROM blocks b WHERE \
                 (b.blocker_id = $1 AND b.blocked_id = u.id) OR (b.blocker_id = u.id AND b.blocked_id = $1)) AS blocked, \
             (u.messages <> 'nobody') AS open \
         FROM users u WHERE u.id = ANY($2) AND u.disabled_at IS NULL",
    )
    .bind(me)
    .bind(them)
    .fetch_all(&state.db)
    .await?)
}

/// Why `me` may not message someone, if they may not.
fn refusal(s: &Standing) -> Option<ApiError> {
    if s.blocked {
        Some(ApiError::refused(
            "cannot_message",
            "you can't message this player",
        ))
    } else if !s.friends {
        Some(ApiError::refused(
            "not_friends",
            "you can message your friends only",
        ))
    } else if !s.open {
        Some(ApiError::refused(
            "cannot_message",
            "this player doesn't take messages",
        ))
    } else {
        None
    }
}

/// People a group's owner adds: each a friend who takes messages, none blocked either way.
async fn addable(state: &AppState, me: Uuid, them: &[Uuid]) -> ApiResult<()> {
    let found = standing(state, me, them).await?;
    if found.len() != them.len() {
        return Err(ApiError::bad("unknown_player", "no player has that id"));
    }
    if let Some(s) = found.iter().find(|s| refusal(s).is_some()) {
        return Err(ApiError::refused(
            "cannot_add",
            format!("you can't add {} to a group", s.nickname),
        ));
    }
    Ok(())
}

#[derive(Serialize)]
struct Started {
    id: Uuid,
}

#[derive(Deserialize)]
struct NewDirect {
    user: Uuid,
}

/// The conversation with a friend, started if there is none yet.
async fn direct(
    State(state): State<AppState>,
    Auth(me): Auth,
    Json(body): Json<NewDirect>,
) -> ApiResult<Json<Started>> {
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    let them = body.user;
    if them == me.id {
        return Err(ApiError::bad("self", "that is you"));
    }
    let found = standing(&state, me.id, &[them]).await?;
    let standing = found.first().ok_or(ApiError::NotFound)?;
    if let Some(no) = refusal(standing) {
        return Err(no);
    }
    let (lo, hi) = if me.id < them {
        (me.id, them)
    } else {
        (them, me.id)
    };
    let pair = format!("{lo}:{hi}");
    let mut tx = state.db.begin().await?;
    let id = Uuid::new_v4();
    // A pair has one conversation: a second request at once waits here for the first.
    let made: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO conversations (id, kind, pair) VALUES ($1, 'direct', $2) ON CONFLICT (pair) DO NOTHING RETURNING id",
    )
    .bind(id)
    .bind(&pair)
    .fetch_optional(&mut *tx)
    .await?;
    if made.is_none() {
        let existing: Uuid = sqlx::query_scalar("SELECT id FROM conversations WHERE pair = $1")
            .bind(&pair)
            .fetch_one(&mut *tx)
            .await?;
        return Ok(Json(Started { id: existing }));
    }
    sqlx::query(
        "INSERT INTO conversation_members (conversation_id, user_id) SELECT $1, unnest($2::uuid[])",
    )
    .bind(id)
    .bind([me.id, them])
    .execute(&mut *tx)
    .await?;
    chat.upsert_users(chat_users(&state, &[me.id, them]).await?)
        .await?;
    chat.create_channel(id, me.id, &[me.id, them], json!({ "kind": "direct" }))
        .await?;
    tx.commit().await?;
    Ok(Json(Started { id }))
}

#[derive(Deserialize)]
struct NewGroup {
    name: String,
    members: Vec<Uuid>,
}

fn others(me: Uuid, members: &[Uuid]) -> Vec<Uuid> {
    members
        .iter()
        .copied()
        .filter(|m| *m != me)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

async fn new_group(
    State(state): State<AppState>,
    Auth(me): Auth,
    Json(body): Json<NewGroup>,
) -> ApiResult<(StatusCode, Json<Started>)> {
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    let name = validate::shown(&body.name, "invalid_name", 1, 48)?;
    let members = others(me.id, &body.members);
    if members.is_empty() {
        return Err(ApiError::bad("invalid_members", "add at least one friend"));
    }
    if members.len() + 1 > MAX_GROUP {
        return Err(ApiError::bad(
            "invalid_members",
            format!("a group has at most {MAX_GROUP} people"),
        ));
    }
    let owned: i64 = sqlx::query_scalar("SELECT count(*) FROM conversations WHERE owner_id = $1")
        .bind(me.id)
        .fetch_one(&state.db)
        .await?;
    if owned >= MAX_OWNED_GROUPS {
        return Err(ApiError::conflict(
            "too_many_groups",
            format!("you can own at most {MAX_OWNED_GROUPS} groups"),
        ));
    }
    addable(&state, me.id, &members).await?;
    let id = Uuid::new_v4();
    let everyone: Vec<Uuid> = std::iter::once(me.id).chain(members).collect();
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO conversations (id, kind, name, owner_id) VALUES ($1, 'group', $2, $3)",
    )
    .bind(id)
    .bind(&name)
    .bind(me.id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO conversation_members (conversation_id, user_id) SELECT $1, unnest($2::uuid[])",
    )
    .bind(id)
    .bind(&everyone)
    .execute(&mut *tx)
    .await?;
    chat.upsert_users(chat_users(&state, &everyone).await?)
        .await?;
    chat.create_channel(
        id,
        me.id,
        &everyone,
        json!({ "kind": "group", "name": name, "owner": me.id }),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Started { id })))
}

#[derive(sqlx::FromRow)]
struct Conversation {
    id: Uuid,
    kind: String,
    name: Option<String>,
    owner_id: Option<Uuid>,
}

/// A conversation `me` is in; anyone else is told it does not exist.
async fn member_of(state: &AppState, me: Uuid, id: Uuid) -> ApiResult<Conversation> {
    sqlx::query_as::<_, Conversation>(
        "SELECT c.id, c.kind, c.name, c.owner_id FROM conversations c \
         JOIN conversation_members m ON m.conversation_id = c.id AND m.user_id = $2 WHERE c.id = $1",
    )
    .bind(id)
    .bind(me)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)
}

/// A group `me` owns.
async fn owned(state: &AppState, me: Uuid, id: Uuid) -> ApiResult<Conversation> {
    let c = member_of(state, me, id).await?;
    if c.kind != "group" {
        return Err(ApiError::NotFound);
    }
    if c.owner_id != Some(me) {
        return Err(ApiError::refused(
            "not_owner",
            "only the group's owner can do that",
        ));
    }
    Ok(c)
}

async fn members(state: &AppState, id: Uuid) -> ApiResult<Vec<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT user_id FROM conversation_members WHERE conversation_id = $1 ORDER BY joined_at, user_id",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?)
}

#[derive(Serialize)]
struct View {
    id: Uuid,
    kind: String,
    name: Option<String>,
    owner_id: Option<Uuid>,
    members: Vec<Person>,
    /// Direct: whether you can write now; when not, why (`not_friends`, `cannot_message`).
    can_send: bool,
    reason: Option<String>,
}

async fn view(state: &AppState, me: Uuid, c: Conversation) -> ApiResult<View> {
    let people = sqlx::query_as::<_, Person>(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL} AS avatar_url \
         FROM conversation_members m JOIN users u ON u.id = m.user_id \
         WHERE m.conversation_id = $1 ORDER BY m.joined_at, u.id"
    ))
    .bind(c.id)
    .fetch_all(&state.db)
    .await?;
    let mut reason = None;
    if c.kind == "direct" {
        let other: Vec<Uuid> = people.iter().map(|p| p.id).filter(|id| *id != me).collect();
        let found = standing(state, me, &other).await?;
        reason = match found.first() {
            None => Some("cannot_message".to_owned()),
            Some(s) => refusal(s).map(|e| match e {
                ApiError::Refused(code, _) => code.to_owned(),
                _ => "cannot_message".to_owned(),
            }),
        };
    }
    Ok(View {
        id: c.id,
        kind: c.kind,
        name: c.name,
        owner_id: c.owner_id,
        members: people,
        can_send: reason.is_none(),
        reason,
    })
}

async fn one(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<View>> {
    let c = member_of(&state, me.id, id).await?;
    Ok(Json(view(&state, me.id, c).await?))
}

#[derive(Deserialize)]
struct Rename {
    name: String,
}

async fn rename(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Rename>,
) -> ApiResult<Json<View>> {
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    owned(&state, me.id, id).await?;
    let name = validate::shown(&body.name, "invalid_name", 1, 48)?;
    chat.set_fields(id, json!({ "name": name })).await?;
    sqlx::query("UPDATE conversations SET name = $2 WHERE id = $1")
        .bind(id)
        .bind(&name)
        .execute(&state.db)
        .await?;
    let c = member_of(&state, me.id, id).await?;
    Ok(Json(view(&state, me.id, c).await?))
}

async fn delete_group(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let chat = chat(&state)?;
    owned(&state, me.id, id).await?;
    chat.delete_channel(id).await?;
    sqlx::query("DELETE FROM conversations WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct NewMembers {
    members: Vec<Uuid>,
}

async fn add_members(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMembers>,
) -> ApiResult<Json<View>> {
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    owned(&state, me.id, id).await?;
    let current = members(&state, id).await?;
    let new: Vec<Uuid> = others(me.id, &body.members)
        .into_iter()
        .filter(|m| !current.contains(m))
        .collect();
    if new.is_empty() {
        let c = member_of(&state, me.id, id).await?;
        return Ok(Json(view(&state, me.id, c).await?));
    }
    if current.len() + new.len() > MAX_GROUP {
        return Err(ApiError::bad(
            "invalid_members",
            format!("a group has at most {MAX_GROUP} people"),
        ));
    }
    addable(&state, me.id, &new).await?;
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO conversation_members (conversation_id, user_id) SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(&new)
    .execute(&mut *tx)
    .await?;
    chat.upsert_users(chat_users(&state, &new).await?).await?;
    chat.add_members(id, &new).await?;
    tx.commit().await?;
    let c = member_of(&state, me.id, id).await?;
    Ok(Json(view(&state, me.id, c).await?))
}

/// The owner removes someone, or anyone leaves (their own id).
async fn remove_member(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let chat = chat(&state)?;
    let c = member_of(&state, me.id, id).await?;
    if c.kind != "group" {
        return Err(ApiError::NotFound);
    }
    let owner = c.owner_id == Some(me.id);
    if user != me.id && !owner {
        return Err(ApiError::refused(
            "not_owner",
            "only the group's owner can do that",
        ));
    }
    let current = members(&state, id).await?;
    if !current.contains(&user) {
        return Err(ApiError::NotFound);
    }
    let rest: Vec<Uuid> = current.into_iter().filter(|m| *m != user).collect();
    let leaving_owner = c.owner_id == Some(user);
    match rest.first() {
        // The last one out: the group goes.
        None => {
            chat.delete_channel(id).await?;
            sqlx::query("DELETE FROM conversations WHERE id = $1")
                .bind(id)
                .execute(&state.db)
                .await?;
        }
        Some(&heir) => {
            chat.remove_members(id, &[user]).await?;
            if leaving_owner {
                chat.set_fields(id, json!({ "owner": heir })).await?;
            }
            let mut tx = state.db.begin().await?;
            sqlx::query(
                "DELETE FROM conversation_members WHERE conversation_id = $1 AND user_id = $2",
            )
            .bind(id)
            .bind(user)
            .execute(&mut *tx)
            .await?;
            if leaving_owner {
                sqlx::query("UPDATE conversations SET owner_id = $2 WHERE id = $1")
                    .bind(id)
                    .bind(heir)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct NewMessage {
    text: String,
}

async fn send(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMessage>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let chat = chat(&state)?;
    check(&state.limits.messages, &me.id)?;
    let c = member_of(&state, me.id, id).await?;
    if c.kind == "direct" {
        let other: Vec<Uuid> = members(&state, id)
            .await?
            .into_iter()
            .filter(|m| *m != me.id)
            .collect();
        let found = standing(&state, me.id, &other).await?;
        let s = found
            .first()
            .ok_or_else(|| ApiError::refused("cannot_message", "you can't message this player"))?;
        if let Some(no) = refusal(s) {
            return Err(no);
        }
    }
    let text = validate::text(&body.text, "invalid_message", 1, MAX_MESSAGE)?;
    let message = chat.send_message(id, me.id, &text).await?;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "id": message.get("id").cloned().unwrap_or(Value::Null) })),
    ))
}

async fn read(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let chat = chat(&state)?;
    member_of(&state, me.id, id).await?;
    chat.mark_read(id, me.id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Before an account goes: its direct conversations and the groups it owns are deleted, it
/// leaves the others, and Stream forgets it and what it wrote. Runs in the background.
pub fn account_deleted(state: &AppState, me: Uuid, gone: Vec<(Uuid, bool)>) {
    let Some(chat) = state.chat.clone() else {
        return;
    };
    tokio::spawn(async move {
        for (id, delete) in gone {
            let result = if delete {
                chat.delete_channel(id).await
            } else {
                chat.remove_members(id, &[me]).await
            };
            if let Err(error) = result {
                tracing::warn!(error = ?error, "could not tidy a conversation in Stream");
            }
        }
        if let Err(error) = chat.delete_users(&[me]).await {
            tracing::warn!(error = ?error, "could not delete a person from Stream");
        }
    });
}

/// The conversations an account is in, each with whether it goes with the account (direct, or
/// a group it owns) or the account only leaves it.
pub async fn conversations_of(state: &AppState, me: Uuid) -> ApiResult<Vec<(Uuid, bool)>> {
    Ok(sqlx::query_as(
        "SELECT c.id, (c.kind = 'direct' OR c.owner_id = $1) FROM conversations c \
         JOIN conversation_members m ON m.conversation_id = c.id AND m.user_id = $1",
    )
    .bind(me)
    .fetch_all(&state.db)
    .await?)
}
