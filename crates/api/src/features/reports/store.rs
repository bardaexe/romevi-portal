// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The reports' SQL.

use sqlx::PgPool;
use uuid::Uuid;

use super::model::{StaffReport, Target};

/// Housekeeping (`app::jobs`): closed reports keep 400 days.
pub const CLEANUP: &[(&str, &str)] = &[(
    "closed reports",
    "DELETE FROM reports WHERE closed_at < now() - interval '400 days'",
)];

/// Whether the target can be reported: any account, or a listed server.
pub async fn target_exists(db: &PgPool, kind: Target, id: Uuid) -> sqlx::Result<bool> {
    let sql = match kind {
        Target::Player => "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)",
        Target::Server => "SELECT EXISTS (SELECT 1 FROM servers WHERE id = $1 AND listed)",
    };
    sqlx::query_scalar(sql).bind(id).fetch_one(db).await
}

pub struct NewReport<'a> {
    pub reporter: Uuid,
    pub kind: Target,
    pub target: Uuid,
    pub reason: &'a str,
    pub details: &'a str,
}

/// Files the report, unless the reporter has one open on that target already.
pub async fn insert(db: &PgPool, report: NewReport<'_>) -> sqlx::Result<()> {
    let column = report.kind.column();
    sqlx::query(&format!(
        "INSERT INTO reports (id, reporter_id, {column}, reason, details) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING"
    ))
    .bind(Uuid::now_v7())
    .bind(report.reporter)
    .bind(report.target)
    .bind(report.reason)
    .bind(report.details)
    .execute(db)
    .await?;
    Ok(())
}

/// The newest 200 open (or closed) reports.
pub async fn queue(db: &PgPool, closed: bool) -> sqlx::Result<Vec<StaffReport>> {
    sqlx::query_as::<_, StaffReport>(
        "SELECT r.id, r.reason, r.details, ru.username::text AS reporter, \
             CASE WHEN r.target_user IS NOT NULL THEN 'player' ELSE 'server' END AS kind, \
             coalesce(r.target_user, r.target_server) AS target_id, \
             coalesce(tu.username::text, ts.name) AS target_name, r.created_at, r.closed_at \
         FROM reports r JOIN users ru ON ru.id = r.reporter_id \
         LEFT JOIN users tu ON tu.id = r.target_user LEFT JOIN servers ts ON ts.id = r.target_server \
         WHERE (r.closed_at IS NOT NULL) = $1 ORDER BY r.created_at DESC LIMIT 200",
    )
    .bind(closed)
    .fetch_all(db)
    .await
}

/// Whether the report was open.
pub async fn close(db: &PgPool, id: Uuid, by: Uuid) -> sqlx::Result<bool> {
    let closed = sqlx::query(
        "UPDATE reports SET closed_at = now(), closed_by = $2 WHERE id = $1 AND closed_at IS NULL",
    )
    .bind(id)
    .bind(by)
    .execute(db)
    .await?
    .rows_affected();
    Ok(closed > 0)
}
