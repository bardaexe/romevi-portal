// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The conversation handlers: the browser's token, direct conversations, groups made, messages.

use std::collections::BTreeSet;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use super::events::chat_users;
use super::model::{Conversation, NewDirect, NewGroup, NewMessage, Standing, Started, Token, View};
use super::store;
use super::stream::{CHANNEL_TYPE, Chat, MAX_MESSAGE};
use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

/// People in one group, its owner included.
pub const MAX_GROUP: usize = 25;
/// The most characters in a group's name.
pub const GROUP_NAME_MAX: usize = 48;

/// Groups one person owns.
const MAX_OWNED_GROUPS: i64 = 20;

pub(super) fn chat(state: &AppState) -> ApiResult<&Chat> {
    state.chat.as_ref().ok_or(ApiError::Unavailable("messages"))
}

/// The browser's key to Stream: it reads the conversations this person is in, and receives
/// their live updates (new messages, `ticket_updated`).
pub async fn token(State(state): State<AppState>, Auth(me): Auth) -> ApiResult<Json<Token>> {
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

/// Why `me` may not message someone, if they may not.
pub(super) fn refusal(standing: &Standing) -> Option<ApiError> {
    if standing.blocked {
        Some(ApiError::refused(
            "cannot_message",
            "you can't message this player",
        ))
    } else if !standing.friends {
        Some(ApiError::refused(
            "not_friends",
            "you can message your friends only",
        ))
    } else if !standing.open {
        Some(ApiError::refused(
            "cannot_message",
            "this player doesn't take messages",
        ))
    } else {
        None
    }
}

/// People a group's owner adds: each a friend who takes messages, none blocked either way.
pub(super) async fn addable(state: &AppState, me: Uuid, them: &[Uuid]) -> ApiResult<()> {
    let found = store::standing(&state.db, me, them).await?;
    if found.len() != them.len() {
        return Err(ApiError::bad("unknown_player", "no player has that id"));
    }
    if let Some(refused) = found.iter().find(|refused| refusal(refused).is_some()) {
        return Err(ApiError::refused(
            "cannot_add",
            format!("you can't add {} to a group", refused.nickname),
        ));
    }
    Ok(())
}

/// The conversation with a friend, started if there is none yet.
pub async fn direct(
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
    let found = store::standing(&state.db, me.id, &[them]).await?;
    if let Some(no) = refusal(found.first().ok_or(ApiError::NotFound)?) {
        return Err(no);
    }
    let (low, high) = if me.id < them {
        (me.id, them)
    } else {
        (them, me.id)
    };
    let pair = format!("{low}:{high}");
    let mut tx = state.db.begin().await?;
    let id = Uuid::new_v4();
    if store::insert_direct(&mut tx, id, &pair).await?.is_none() {
        let existing = store::direct_of(&mut tx, &pair).await?;
        return Ok(Json(Started { id: existing }));
    }
    store::add_members(&mut tx, id, &[me.id, them]).await?;
    chat.upsert_users(chat_users(&state, &[me.id, them]).await?)
        .await?;
    chat.create_channel(id, me.id, &[me.id, them], json!({ "kind": "direct" }))
        .await?;
    tx.commit().await?;
    Ok(Json(Started { id }))
}

/// The other people named, each once.
pub(super) fn others(me: Uuid, members: &[Uuid]) -> Vec<Uuid> {
    members
        .iter()
        .copied()
        .filter(|member| *member != me)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub(super) fn too_big() -> ApiError {
    ApiError::bad(
        "invalid_members",
        format!("a group has at most {MAX_GROUP} people"),
    )
}

pub async fn new_group(
    State(state): State<AppState>,
    Auth(me): Auth,
    Json(body): Json<NewGroup>,
) -> ApiResult<(StatusCode, Json<Started>)> {
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    let name = validate::shown(&body.name, "invalid_name", 1, GROUP_NAME_MAX)?;
    let members = others(me.id, &body.members);
    if members.is_empty() {
        return Err(ApiError::bad("invalid_members", "add at least one friend"));
    }
    if members.len() + 1 > MAX_GROUP {
        return Err(too_big());
    }
    if store::owned_groups(&state.db, me.id).await? >= MAX_OWNED_GROUPS {
        return Err(ApiError::conflict(
            "too_many_groups",
            format!("you can own at most {MAX_OWNED_GROUPS} groups"),
        ));
    }
    addable(&state, me.id, &members).await?;
    let id = Uuid::new_v4();
    let everyone: Vec<Uuid> = std::iter::once(me.id).chain(members).collect();
    let mut tx = state.db.begin().await?;
    store::insert_group(&mut tx, id, &name, me.id).await?;
    store::add_members(&mut tx, id, &everyone).await?;
    chat.upsert_users(chat_users(&state, &everyone).await?)
        .await?;
    let custom = json!({ "kind": "group", "name": name, "owner": me.id });
    chat.create_channel(id, me.id, &everyone, custom).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(Started { id })))
}

/// A conversation `me` is in; anyone else is told it does not exist.
pub(super) async fn member_of(state: &AppState, me: Uuid, id: Uuid) -> ApiResult<Conversation> {
    store::member_of(&state.db, me, id)
        .await?
        .ok_or(ApiError::NotFound)
}

/// For a direct conversation: why `me` cannot write in it now, if they cannot.
async fn direct_refusal(state: &AppState, me: Uuid, people: &[Uuid]) -> ApiResult<Option<String>> {
    let other: Vec<Uuid> = people.iter().copied().filter(|id| *id != me).collect();
    let found = store::standing(&state.db, me, &other).await?;
    Ok(match found.first() {
        None => Some("cannot_message".to_owned()),
        Some(standing) => refusal(standing).map(|error| match error {
            ApiError::Refused(code, _) => code.to_owned(),
            _ => "cannot_message".to_owned(),
        }),
    })
}

pub(super) async fn view(
    state: &AppState,
    me: Uuid,
    conversation: Conversation,
) -> ApiResult<View> {
    let people = store::member_people(&state.db, conversation.id).await?;
    let reason = match conversation.kind.as_str() {
        "direct" => {
            let ids: Vec<Uuid> = people.iter().map(|person| person.id).collect();
            direct_refusal(state, me, &ids).await?
        }
        _ => None,
    };
    Ok(View {
        id: conversation.id,
        kind: conversation.kind,
        name: conversation.name,
        owner_id: conversation.owner_id,
        members: people,
        can_send: reason.is_none(),
        reason,
    })
}

pub async fn one(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<View>> {
    let conversation = member_of(&state, me.id, id).await?;
    Ok(Json(view(&state, me.id, conversation).await?))
}

pub async fn send(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMessage>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    send_as(&state, me.id, id, &body.text).await
}

/// `me` writes `text` in conversation `id`, after the same checks wherever it comes from (the
/// browser or the launcher). Answers `201 {id}`.
pub(super) async fn send_as(
    state: &AppState,
    me: Uuid,
    id: Uuid,
    text: &str,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let chat = chat(state)?;
    check(&state.limits.messages, &me)?;
    let conversation = member_of(state, me, id).await?;
    if conversation.kind == "direct" {
        let members = store::members(&state.db, id).await?;
        let other: Vec<Uuid> = members.into_iter().filter(|member| *member != me).collect();
        let found = store::standing(&state.db, me, &other).await?;
        let standing = found
            .first()
            .ok_or_else(|| ApiError::refused("cannot_message", "you can't message this player"))?;
        if let Some(no) = refusal(standing) {
            return Err(no);
        }
    }
    let text = validate::text(text, "invalid_message", 1, MAX_MESSAGE)?;
    let message = chat.send_message(id, me, &text).await?;
    let id = message.get("id").cloned().unwrap_or(Value::Null);
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn read(
    State(state): State<AppState>,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    read_as(&state, me.id, id).await
}

/// Marks conversation `id` read for `me` (a member), in Stream: the portal and the launcher
/// show the same unread counts.
pub(super) async fn read_as(state: &AppState, me: Uuid, id: Uuid) -> ApiResult<StatusCode> {
    let chat = chat(state)?;
    member_of(state, me, id).await?;
    chat.mark_read(id, me).await?;
    Ok(StatusCode::NO_CONTENT)
}
