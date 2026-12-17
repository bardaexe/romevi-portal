// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's conversations, with its access token. The launcher holds no connection to
//! Stream (its browser token is for the portal's own pages): it asks here, every minute or so,
//! and the portal reads Stream server-side as the player. Writing and marking read go through
//! the same checks as the browser's routes.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::Value;
use uuid::Uuid;

use super::inbox::{lines, summaries, unread};
use super::model::{Inbox, NewMessage, Thread};
use super::routes::{chat, member_of, read_as, send_as, view};
use super::store;
use crate::identity::LauncherAuth;
use crate::platform::error::ApiResult;
use crate::platform::limits::check;
use crate::state::AppState;

/// Conversations the launcher's list shows: the most recent ones, as the portal's list.
const CONVERSATIONS_LISTED: usize = 30;
/// Messages of each conversation in the list: the last one is all it shows.
const LIST_MESSAGES: usize = 1;
/// Messages an open conversation shows: the latest ones.
const THREAD_MESSAGES: usize = 50;

/// `GET /launcher/chat/conversations`: the player's conversations, the most recent first.
pub async fn conversations(
    State(state): State<AppState>,
    LauncherAuth(me): LauncherAuth,
) -> ApiResult<Json<Inbox>> {
    let chat = chat(&state)?;
    check(&state.limits.inbox, &me.id)?;
    if !store::in_any(&state.db, me.id).await? {
        return Ok(Json(Inbox {
            conversations: Vec::new(),
            unread: 0,
        }));
    }
    let answer = chat
        .query_channels(me.id, CONVERSATIONS_LISTED, LIST_MESSAGES)
        .await?;
    let conversations = summaries(&answer, me.id);
    let unread = conversations.iter().map(|summary| summary.unread).sum();
    Ok(Json(Inbox {
        conversations,
        unread,
    }))
}

/// `GET /launcher/chat/conversations/{id}`: one conversation with its latest messages.
pub async fn thread(
    State(state): State<AppState>,
    LauncherAuth(me): LauncherAuth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Thread>> {
    let chat = chat(&state)?;
    check(&state.limits.inbox, &me.id)?;
    let conversation = member_of(&state, me.id, id).await?;
    let view = view(&state, me.id, conversation).await?;
    let answer = chat.query_channel(id, me.id, THREAD_MESSAGES).await?;
    Ok(Json(Thread {
        view,
        messages: lines(&answer),
        unread: unread(&answer, me.id),
    }))
}

/// `POST /launcher/chat/conversations/{id}/messages`: as `POST /chat/conversations/{id}/messages`.
pub async fn send(
    State(state): State<AppState>,
    LauncherAuth(me): LauncherAuth,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMessage>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    send_as(&state, me.id, id, &body.text).await
}

/// `POST /launcher/chat/conversations/{id}/read`: as `POST /chat/conversations/{id}/read`.
pub async fn read(
    State(state): State<AppState>,
    LauncherAuth(me): LauncherAuth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    read_as(&state, me.id, id).await
}
