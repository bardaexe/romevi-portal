// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the account endpoints read and answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::identity::User;

/// The signed-in person, or null.
#[derive(Serialize)]
pub struct Me {
    pub user: Option<User>,
}

#[derive(Deserialize)]
pub struct Register {
    pub username: String,
    pub email: String,
    pub nickname: String,
    pub password: Zeroizing<String>,
    /// "I am 18 or older": ROME VI is for adults only. Required; when it was given is stored, no
    /// birth date is asked.
    #[serde(default)]
    pub adult: bool,
    /// The version of the terms they agreed to, as the form showed it. Required.
    #[serde(default)]
    pub terms: Option<i32>,
}

/// "I agree to the terms", for an account made before their current version.
#[derive(Deserialize)]
pub struct AcceptTerms {
    /// The version the person was shown.
    pub version: Option<i32>,
}

#[derive(Deserialize)]
pub struct Login {
    /// A username or an email.
    pub login: String,
    pub password: Zeroizing<String>,
}

#[derive(Deserialize)]
pub struct AvailabilityQuery {
    pub username: Option<String>,
    pub email: Option<String>,
}

#[derive(Serialize, Default)]
pub struct Availability {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<bool>,
}

#[derive(Deserialize)]
pub struct TokenBody {
    pub token: String,
}

#[derive(Deserialize)]
pub struct Forgot {
    pub email: String,
}

#[derive(Deserialize)]
pub struct Reset {
    pub token: String,
    pub password: Zeroizing<String>,
}

/// What changes; a field left out stays.
#[derive(Deserialize)]
pub struct ProfileChange {
    pub nickname: Option<String>,
    /// A few lines about yourself, on your profile (at most 1000 characters; empty clears it).
    pub about: Option<String>,
}

#[derive(Deserialize)]
pub struct ChangeEmail {
    pub email: String,
    #[serde(default)]
    pub password: Option<Zeroizing<String>>,
}

#[derive(Deserialize)]
pub struct ChangePassword {
    #[serde(default)]
    pub current_password: Option<Zeroizing<String>>,
    pub new_password: Zeroizing<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct SessionInfo {
    pub id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    pub current: bool,
}

/// A launcher signed in to the account (an OAuth grant), for the account page.
#[derive(Serialize, sqlx::FromRow)]
pub struct LauncherSignIn {
    pub id: Uuid,
    pub device: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub last_seen_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct DeleteAccount {
    #[serde(default)]
    pub password: Option<Zeroizing<String>>,
    /// The username, typed again.
    pub confirm: String,
}
