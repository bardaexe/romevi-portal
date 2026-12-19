// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Quotas: the caps every account has, the same for everyone and free. They protect the service
//! from abuse (a flooded server list); nothing raises them for one account.
//!
//! Other features check them here: [`lock_account`] inside the transaction that creates
//! something, then [`within`].

mod model;
mod store;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

use model::{Limits, Quotas};
pub use store::lock_account;

/// Bytes in a mebibyte.
const MEBIBYTE: i64 = 1024 * 1024;

/// The most servers one account can have: each is a license key and a server-list entry, so the
/// cap keeps one account from flooding the list. Ten covers live, test and staging servers.
pub const SERVERS_PER_ACCOUNT: i64 = 10;
/// The most bytes one asset upload may have: the upload is read into memory and packaged in the
/// API process. Larger uploads never reach the handler.
pub const UPLOAD_CAP: usize = 64 * MEBIBYTE as usize;

/// `/quotas`.
pub fn routes() -> Router<AppState> {
    Router::new().route("/quotas", get(quotas))
}

/// Refused with `409 quota_reached` when `used` already reaches `limit`.
pub fn within(limit: i64, used: i64, what: &str) -> ApiResult<()> {
    if used >= limit {
        return Err(ApiError::conflict(
            "quota_reached",
            format!("an account can have {limit} {what}; remove one first"),
        ));
    }
    Ok(())
}

async fn quotas(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Quotas>> {
    let usage = store::usage(&state.db, user.id).await?;
    let limits = Limits {
        servers: SERVERS_PER_ACCOUNT,
        upload_bytes: UPLOAD_CAP as i64,
    };
    Ok(Json(Quotas { limits, usage }))
}
