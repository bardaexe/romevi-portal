// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The audit log: who did what, from where. A failed write is logged, never answered.

use uuid::Uuid;

use crate::platform::http::ClientIp;
use crate::state::AppState;

/// Housekeeping (`app::jobs`): the audit log keeps 400 days.
pub const CLEANUP: &[(&str, &str)] = &[(
    "audit log",
    "DELETE FROM audit_log WHERE created_at < now() - interval '400 days'",
)];

pub async fn audit(
    state: &AppState,
    user_id: Option<Uuid>,
    ip: Option<ClientIp>,
    action: &str,
    detail: serde_json::Value,
) {
    let result = sqlx::query(
        "INSERT INTO audit_log (user_id, ip, action, detail) VALUES ($1, $2::inet, $3, $4)",
    )
    .bind(user_id)
    .bind(ip.map(|i| i.0.to_string()))
    .bind(action)
    .bind(detail)
    .execute(&state.db)
    .await;
    if let Err(error) = result {
        tracing::error!(%error, action, "audit log write failed");
    }
}
