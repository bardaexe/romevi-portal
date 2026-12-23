// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a group's owner does to it (rename, delete, add people, remove someone), and leaving.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::events::chat_users;
use super::live::{Event, tell};
use super::model::{Conversation, NewMembers, Rename, View};
use super::routes::{GROUP_NAME_MAX, MAX_GROUP, addable, chat, member_of, others, too_big, view};
use super::store;
use crate::identity::Asker;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

fn not_owner() -> ApiError {
    ApiError::refused("not_owner", "only the group's owner can do that")
}

/// A group `me` owns.
async fn owned(state: &AppState, me: Uuid, id: Uuid) -> ApiResult<Conversation> {
    let conversation = member_of(state, me, id).await?;
    if conversation.kind != "group" {
        return Err(ApiError::NotFound);
    }
    if conversation.owner_id != Some(me) {
        return Err(not_owner());
    }
    Ok(conversation)
}

/// Tells everyone in the group what changed in it. The change is done: a failure is only logged.
async fn tell_members(state: &AppState, id: Uuid, kind: &str) {
    match store::members(&state.db, id).await {
        Ok(members) => tell(state, members, Event::of(kind, id)).await,
        Err(error) => tracing::warn!(%error, "could not read whom to tell of a group's change"),
    }
}

async fn current_view(state: &AppState, me: Uuid, id: Uuid) -> ApiResult<Json<View>> {
    let conversation = member_of(state, me, id).await?;
    Ok(Json(view(state, me, conversation).await?))
}

pub async fn rename<Who: Asker>(
    State(state): State<AppState>,
    who: Who,
    Path(id): Path<Uuid>,
    Json(body): Json<Rename>,
) -> ApiResult<Json<View>> {
    let me = who.user();
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    owned(&state, me.id, id).await?;
    let name = validate::shown(&body.name, "invalid_name", 1, GROUP_NAME_MAX)?;
    chat.set_fields(id, json!({ "name": name })).await?;
    store::rename(&state.db, id, &name).await?;
    tell_members(&state, id, "channel.updated").await;
    current_view(&state, me.id, id).await
}

pub async fn delete_group<Who: Asker>(
    State(state): State<AppState>,
    who: Who,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let me = who.user();
    let chat = chat(&state)?;
    owned(&state, me.id, id).await?;
    let members = store::members(&state.db, id).await?;
    chat.delete_channel(id).await?;
    store::delete(&state.db, id).await?;
    tell(&state, members, Event::of("channel.deleted", id)).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_members<Who: Asker>(
    State(state): State<AppState>,
    who: Who,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMembers>,
) -> ApiResult<Json<View>> {
    let me = who.user();
    let chat = chat(&state)?;
    check(&state.limits.conversations, &me.id)?;
    owned(&state, me.id, id).await?;
    let current = store::members(&state.db, id).await?;
    let new: Vec<Uuid> = others(me.id, &body.members)
        .into_iter()
        .filter(|member| !current.contains(member))
        .collect();
    if new.is_empty() {
        return current_view(&state, me.id, id).await;
    }
    if current.len() + new.len() > MAX_GROUP {
        return Err(too_big());
    }
    addable(&state, me.id, &new).await?;
    let mut tx = state.db.begin().await?;
    store::add_members(&mut tx, id, &new).await?;
    chat.upsert_users(chat_users(&state, &new).await?).await?;
    chat.add_members(id, &new).await?;
    tx.commit().await?;
    tell_members(&state, id, "member.added").await;
    current_view(&state, me.id, id).await
}

/// The owner removes someone, or anyone leaves (their own id).
pub async fn remove_member<Who: Asker>(
    State(state): State<AppState>,
    who: Who,
    Path((id, user)): Path<(Uuid, Uuid)>,
) -> ApiResult<StatusCode> {
    let me = who.user();
    let chat = chat(&state)?;
    let conversation = member_of(&state, me.id, id).await?;
    if conversation.kind != "group" {
        return Err(ApiError::NotFound);
    }
    if user != me.id && conversation.owner_id != Some(me.id) {
        return Err(not_owner());
    }
    let current = store::members(&state.db, id).await?;
    if !current.contains(&user) {
        return Err(ApiError::NotFound);
    }
    let heir = current.into_iter().find(|member| *member != user);
    let Some(heir) = heir else {
        // The last one out: the group goes.
        chat.delete_channel(id).await?;
        store::delete(&state.db, id).await?;
        tell(&state, vec![user], Event::of("channel.deleted", id)).await;
        return Ok(StatusCode::NO_CONTENT);
    };
    let leaving_owner = conversation.owner_id == Some(user);
    chat.remove_members(id, &[user]).await?;
    if leaving_owner {
        chat.set_fields(id, json!({ "owner": heir })).await?;
    }
    store::leave(&state.db, id, user, leaving_owner.then_some(heir)).await?;
    let removed = Event::of("notification.removed_from_channel", id);
    tell(&state, vec![user], removed).await;
    tell_members(&state, id, "member.removed").await;
    Ok(StatusCode::NO_CONTENT)
}
