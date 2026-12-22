// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The terms of use (`/terms` on the portal): which version is in force, and an account's
//! agreement to it. Every agreement is kept with its version and time (`terms_acceptances`).

use sqlx::PgPool;
use uuid::Uuid;

use super::User;
use crate::platform::error::{ApiError, ApiResult};

/// The version in force, as a literal for `concat!`. Raised together with the page
/// (`web/src/lib/terms.ts`) when the terms change in meaning: everyone is then asked again.
macro_rules! terms_version {
    () => {
        1
    };
}
pub(super) use terms_version;

pub const TERMS_VERSION: i32 = terms_version!();

/// Checks that `version`, which the person was shown, is the one in force.
pub fn check_version(version: Option<i32>) -> ApiResult<()> {
    match version {
        Some(TERMS_VERSION) => Ok(()),
        Some(_) => Err(ApiError::conflict(
            "terms_changed",
            "the terms have changed: reload the page and read them again",
        )),
        None => Err(ApiError::bad(
            "terms_not_accepted",
            "agree to the terms to sign up",
        )),
    }
}

/// Keeps that `user` agreed to the version in force; the first time counts.
pub async fn accept(db: &PgPool, user: Uuid) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO terms_acceptances (user_id, version) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user)
    .bind(TERMS_VERSION)
    .execute(db)
    .await?;
    Ok(())
}

impl User {
    /// Agreed to the terms in force. Needed to create a server.
    pub fn require_terms(&self) -> ApiResult<()> {
        if self.terms_due {
            Err(ApiError::Refused(
                "terms_not_accepted",
                "agree to the current terms first, on the portal".into(),
            ))
        } else {
            Ok(())
        }
    }
}
