// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the friends endpoints read and answer.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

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
pub struct Friends {
    pub friends: Vec<Friend>,
    /// Asking to be friends with you.
    pub incoming: Vec<Person>,
    /// You asked; they have not answered.
    pub outgoing: Vec<Person>,
    pub blocked: Vec<Person>,
}

#[derive(sqlx::FromRow)]
pub struct FriendRow {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub online: bool,
    pub playing: bool,
    pub server_id: Option<Uuid>,
    pub server_name: Option<String>,
    pub server_icon: Option<String>,
}

/// A row of one of the lists (`friends`, `incoming`, `outgoing`, `blocked`); outside `friends`
/// the presence fields are false and empty.
#[derive(sqlx::FromRow)]
pub struct ListRow {
    pub list: String,
    #[sqlx(flatten)]
    pub row: FriendRow,
}

#[derive(Deserialize)]
pub struct NewRequest {
    pub username: String,
}

#[derive(Serialize)]
pub struct RequestState {
    /// `requested`: waiting for them. `friends`: they had asked you, so you are friends now.
    pub status: &'static str,
}
