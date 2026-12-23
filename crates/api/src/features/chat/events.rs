// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What other features tell Stream: a person's new name or picture, a ticket that changed, an
//! account that goes. All in the background; a failure is logged.

use std::collections::BTreeSet;

use serde_json::json;
use uuid::Uuid;

use super::live::{Event, tell};
use super::store;
use super::stream::ChatUser;
use crate::identity::user;
use crate::state::AppState;

/// These people as Stream should show them, from the portal's database.
pub async fn chat_users(state: &AppState, ids: &[Uuid]) -> anyhow::Result<Vec<ChatUser>> {
    let rows = store::people(&state.db, ids).await?;
    Ok(rows
        .into_iter()
        .map(|(id, name, avatar)| ChatUser {
            id: id.to_string(),
            name,
            image: avatar.map(|tag| state.config.link(&user::avatar_path(id, &tag))),
            role: "user",
        })
        .collect())
}

/// Shows a new nickname or picture in conversations, in the background.
pub fn profile_changed(state: &AppState, user: Uuid) {
    let Some(chat) = state.chat.clone() else {
        return;
    };
    let state = state.clone();
    tokio::spawn(async move {
        let result = async { chat.upsert_users(chat_users(&state, &[user]).await?).await }.await;
        if let Err(error) = result {
            tracing::warn!(error = ?error, "could not update a person in Stream");
        }
    });
}

/// Tells the ticket's owner and the support staff that it changed, in the background.
pub fn ticket_changed(state: &AppState, ticket: Uuid, owner: Uuid) {
    let Some(chat) = state.chat.clone() else {
        return;
    };
    let state = state.clone();
    tokio::spawn(async move {
        let staff = store::staff(&state.db).await.unwrap_or_default();
        let mut people: BTreeSet<Uuid> = staff.into_iter().collect();
        people.insert(owner);
        // The launcher shows the player's own tickets only.
        tell(&state, vec![owner], Event::ticket()).await;
        for person in people {
            // Someone who never opened the portal since messages arrived is not in Stream yet;
            // they have no page to update either.
            if let Err(error) = chat
                .user_event(person, "ticket_updated", json!({ "ticket": ticket }))
                .await
            {
                tracing::debug!(error = ?error, "ticket event not delivered");
            }
        }
    });
}

/// The conversations an account is in, each with whether it goes with the account (direct, or
/// a group it owns) or the account only leaves it. Read before the account's rows go.
pub async fn conversations_of(state: &AppState, me: Uuid) -> sqlx::Result<Vec<(Uuid, bool)>> {
    store::conversations_of(&state.db, me).await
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
