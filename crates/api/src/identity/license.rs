// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A game server's license key: `Authorization: License romevi_sk_…`. The portal keeps only its
//! SHA-256. Lookups are kept in memory by that hash (`license_cache`); a rotated or deleted key
//! still stops at once: the instance that rotates or deletes drops it, the others hear of it from
//! the database, and while they cannot hear, an entry lives a minute at most.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use governor::DefaultKeyedRateLimiter;
use uuid::Uuid;

use super::license_cache::Found;
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// License keys start with this.
pub const LICENSE_PREFIX: &str = "romevi_sk_";
/// The longest license key read; ours are shorter.
const KEY_MAX: usize = 96;
/// Characters of a key shown after its prefix, to tell keys apart.
const SHOWN_CHARACTERS: usize = 6;

/// The server a license key belongs to.
pub struct License {
    pub server_id: Uuid,
    /// The account that owns the server: always an admin on it.
    pub owner_id: Uuid,
    pub max_slots: Option<i32>,
}

impl FromRequestParts<AppState> for License {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Self::checked(parts, state, &state.limits.game).await
    }
}

/// The scheme a game server sends its key with: `Authorization: License <key>`.
const SCHEME: &str = "License ";

/// Whether the request is sent with a license key (`Authorization: License …`), valid or not:
/// endpoints open to several kinds of caller read it as a game server's.
pub fn carried(parts: &Parts) -> bool {
    parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok())
        .is_some_and(|value| value.starts_with(SCHEME))
}

/// The key the request carries, if it is shaped like one.
fn presented(parts: &Parts) -> ApiResult<&str> {
    let value = parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok())
        .ok_or_else(|| {
            ApiError::denied(
                "license_missing",
                "send the license key: Authorization: License <key>",
            )
        })?;
    value
        .strip_prefix(SCHEME)
        .or_else(|| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|key| key.starts_with(LICENSE_PREFIX) && key.len() <= KEY_MAX)
        .ok_or_else(|| ApiError::denied("license_invalid", "that is not a ROME VI license key"))
}

impl License {
    /// The license the request carries, counted against `limiter` (by the key's hash).
    pub async fn checked(
        parts: &Parts,
        state: &AppState,
        limiter: &DefaultKeyedRateLimiter<Vec<u8>>,
    ) -> ApiResult<Self> {
        let hash = crypto::sha256(presented(parts)?.as_bytes());
        check(limiter, &hash.to_vec())?;
        match looked_up(state, hash).await? {
            Some(Found {
                server_id,
                owner_id,
                max_slots,
                disabled: false,
            }) => Ok(License {
                server_id,
                owner_id,
                max_slots,
            }),
            Some(_) => Err(ApiError::Forbidden(
                "the account that owns this license is disabled",
            )),
            None => Err(ApiError::denied(
                "license_invalid",
                "this license key is unknown or was rotated",
            )),
        }
    }
}

/// What the key with this hash belongs to: from this instance's cache when it can be trusted,
/// else from the database (kept when found).
async fn looked_up(state: &AppState, hash: [u8; 32]) -> ApiResult<Option<Found>> {
    let live_connection = state
        .notices
        .live()
        .then(|| state.notices.connections());
    if let Some(found) = state.licenses.get(&hash, live_connection) {
        return Ok(Some(found));
    }
    let drops_before = state.licenses.drops();
    let row: Option<(Uuid, Uuid, Option<i32>, bool)> = sqlx::query_as(
        "SELECT s.id, s.owner_id, p.max_slots, u.disabled_at IS NOT NULL FROM servers s JOIN users u ON u.id = s.owner_id \
         JOIN plans p ON p.id = u.plan_id WHERE s.license_hash = $1",
    )
    .bind(&hash[..])
    .fetch_optional(&state.db)
    .await?;
    let found = row.map(|(server_id, owner_id, max_slots, disabled)| Found {
        server_id,
        owner_id,
        max_slots,
        disabled,
    });
    // An unknown key is never kept: a key made a moment later must work at once.
    if let Some(found) = found {
        state
            .licenses
            .keep(hash, found, live_connection, drops_before);
    }
    Ok(found)
}

/// A new key: the key (shown once), its SHA-256 (kept) and the prefix it is recognised by.
pub fn new_key() -> (String, [u8; 32], String) {
    let (key, hash) = crypto::token(LICENSE_PREFIX);
    let prefix = format!("{}…", &key[..LICENSE_PREFIX.len() + SHOWN_CHARACTERS]);
    (key, hash, prefix)
}
