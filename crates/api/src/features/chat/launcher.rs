// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's conversations, with its access token: it has no connection to Stream, so the
//! portal reads Stream server-side as the player. What happens meanwhile it hears in `live.rs`;
//! everything else it does with messages goes through the browser's own handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use serde::Deserialize;
use uuid::Uuid;

use super::inbox::{lines, summaries, unread};
use super::model::{Inbox, Thread};
use super::routes::{chat, member_of, view};
use super::store;
use crate::identity::LauncherAuth;
use crate::platform::error::{ApiError, ApiResult};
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
    let events_url = state.config.api_link("/api/v1/launcher/chat/events");
    if !store::in_any(&state.db, me.id).await? {
        return Ok(Json(Inbox {
            conversations: Vec::new(),
            unread: 0,
            events_url,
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
        events_url,
    }))
}

/// The longest id of a message (Stream's are a person's id and a UUID).
const MESSAGE_ID_MAX: usize = 128;

#[derive(Deserialize)]
pub struct Before {
    /// The oldest message the launcher has: those before it are wanted.
    before: Option<String>,
}

/// `GET /launcher/chat/conversations/{id}?before=`: one conversation with its latest messages, or
/// the ones before a message.
pub async fn thread(
    State(state): State<AppState>,
    LauncherAuth(me): LauncherAuth,
    Path(id): Path<Uuid>,
    Query(Before { before }): Query<Before>,
) -> ApiResult<Json<Thread>> {
    let chat = chat(&state)?;
    check(&state.limits.inbox, &me.id)?;
    if before
        .as_ref()
        .is_some_and(|before| before.len() > MESSAGE_ID_MAX)
    {
        return Err(ApiError::bad("invalid_message", "no message has that id"));
    }
    let conversation = member_of(&state, me.id, id).await?;
    let view = view(&state, me.id, conversation).await?;
    let answer = chat
        .query_channel(id, me.id, THREAD_MESSAGES, before.as_deref())
        .await?;
    Ok(Json(Thread {
        view,
        messages: lines(&answer),
        unread: unread(&answer, me.id),
    }))
}
