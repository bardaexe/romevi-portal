// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the launcher's endpoints read and answer.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::identity::User;

#[derive(Serialize)]
pub struct LauncherUser {
    id: Uuid,
    username: String,
    nickname: String,
    roles: Vec<String>,
    /// A confirmed email: needed to share benchmark sessions.
    trusted: bool,
    /// The profile picture, on the portal (a path: put the portal's address before it).
    avatar_url: Option<String>,
}

impl From<&User> for LauncherUser {
    fn from(user: &User) -> Self {
        Self {
            id: user.id,
            username: user.username.clone(),
            nickname: user.nickname.clone(),
            roles: user.roles.clone(),
            trusted: user.trusted(),
            avatar_url: user.avatar_url.clone(),
        }
    }
}

#[derive(Deserialize)]
pub struct JoinRequest {
    /// The game server's sign-in key (64 hex), as the server publishes it.
    pub audience: String,
    /// The server's portal id, when the player chose a listed server: their play session there
    /// starts, so the server may ask for their profile (`profile_sharing`). Older launchers
    /// leave it out.
    #[serde(default)]
    pub server: Option<Uuid>,
    /// The key (64 hex) the server proved on the launcher's connection. The ticket carries it when
    /// the portal has no key of its own for `server`; the answer never repeats it, as the portal
    /// does not vouch for it.
    #[serde(default)]
    pub connection_key: Option<String>,
    /// The guard session of this launcher, when it has one.
    #[serde(default)]
    pub guard_session: Option<Uuid>,
}

#[derive(Serialize)]
pub struct JoinTicket {
    pub ticket: String,
    pub expires_in: i64,
    /// With `server`: the server key (64 hex) of that server's live lease, listed or not, read
    /// now; the launcher and the game connect with it pinned. Null without `server`, while the
    /// server is not running, and for older servers.
    pub key: Option<String>,
    /// The integrity level the ticket carries (`attested`, `attested-virtual`, `unattested`), or
    /// `none` on a portal without the anti-cheat service.
    pub guard: String,
    /// Until when this PC may join servers that ask for more than its level, in Unix seconds. Only
    /// there for a PC with such a pass.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard_pass_until: Option<i64>,
    /// The ticket is for a project test server.
    pub project_test: bool,
}

#[derive(Deserialize)]
pub struct ProblemReport {
    pub subject: String,
    pub body: String,
}

#[derive(Serialize)]
pub struct ReportSent {
    pub id: Uuid,
    pub number: i64,
    /// The ticket's page on the portal, where staff answer.
    pub url: String,
}
