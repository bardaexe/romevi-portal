// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The SQL of the block list and of the reports about mods.

use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::model::{Block, Blocked, ListRow, Report, SignIn};
use super::names::Kind;

/// Housekeeping (`app::jobs`): closed reports keep 400 days, as those of players do. Blocks stay.
pub const CLEANUP: &[(&str, &str)] = &[(
    "closed mod reports",
    "DELETE FROM mod_reports WHERE closed_at < now() - interval '400 days'",
)];

/// The serial and the sign-in. Read before [`blocked`]: entries may be newer than the serial they go out
/// under, never older.
pub async fn list(db: &PgPool) -> sqlx::Result<ListRow> {
    sqlx::query_as("SELECT serial, vicemods_on, client_id, authorize_url, token_url FROM mod_list")
        .fetch_one(db)
        .await
}

/// Everything blocked now, in one order.
pub async fn blocked(db: &PgPool) -> sqlx::Result<Vec<Blocked>> {
    sqlx::query_as(
        "SELECT kind, value, name, why FROM mod_blocks WHERE lifted_at IS NULL ORDER BY created_at, id",
    )
    .fetch_all(db)
    .await
}

/// Every entry, those in force first, the newest first; the 1000 newest.
pub async fn blocks(db: &PgPool) -> sqlx::Result<Vec<Block>> {
    sqlx::query_as(
        "SELECT b.id, b.kind, b.value, b.name, b.why, b.reason, cu.username::text AS created_by, b.created_at, \
             lu.username::text AS lifted_by, b.lifted_at, b.lift_reason \
         FROM mod_blocks b LEFT JOIN users cu ON cu.id = b.created_by LEFT JOIN users lu ON lu.id = b.lifted_by \
         ORDER BY (b.lifted_at IS NOT NULL), b.created_at DESC LIMIT 1000",
    )
    .fetch_all(db)
    .await
}

/// The list changed: its serial goes up with the change itself.
async fn changed(tx: &mut Transaction<'_, Postgres>) -> sqlx::Result<()> {
    sqlx::query("UPDATE mod_list SET serial = serial + 1")
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub struct NewBlock<'a> {
    pub kind: Kind,
    pub value: &'a str,
    pub name: &'a str,
    pub why: &'a str,
    pub reason: &'a str,
    pub by: Uuid,
}

/// The new entry's id; None when it is blocked already.
pub async fn block(db: &PgPool, new: NewBlock<'_>) -> sqlx::Result<Option<Uuid>> {
    let mut tx = db.begin().await?;
    let id: Option<Uuid> = sqlx::query_scalar(
        "INSERT INTO mod_blocks (id, kind, value, name, why, reason, created_by) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(new.kind.name())
    .bind(new.value)
    .bind(new.name)
    .bind(new.why)
    .bind(new.reason)
    .bind(new.by)
    .fetch_optional(&mut *tx)
    .await?;
    if id.is_some() {
        changed(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(id)
}

/// Whether the entry was in force.
pub async fn lift(db: &PgPool, id: Uuid, by: Uuid, reason: &str) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let lifted = sqlx::query(
        "UPDATE mod_blocks SET lifted_at = now(), lifted_by = $2, lift_reason = $3 WHERE id = $1 AND lifted_at IS NULL",
    )
    .bind(id)
    .bind(by)
    .bind(reason)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    if lifted {
        changed(&mut tx).await?;
    }
    tx.commit().await?;
    Ok(lifted)
}

/// Switches Vice Mods on or off as a source; a sign-in that is set stays.
pub async fn switch_vicemods(db: &PgPool, on: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE mod_list SET vicemods_on = $1, serial = serial + 1")
        .bind(on)
        .execute(db)
        .await?;
    Ok(())
}

/// Sets how players sign in at Vice Mods, and switches it on; None forgets it and switches it off.
pub async fn set_sign_in(db: &PgPool, sign_in: Option<&SignIn>) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE mod_list SET client_id = $1, authorize_url = $2, token_url = $3, \
         vicemods_on = $1 IS NOT NULL, serial = serial + 1",
    )
    .bind(sign_in.map(|one| &one.client_id))
    .bind(sign_in.map(|one| &one.authorize_url))
    .bind(sign_in.map(|one| &one.token_url))
    .execute(db)
    .await?;
    Ok(())
}

pub struct NewReport<'a> {
    pub reporter: Uuid,
    pub name: &'a str,
    pub sha256: Option<&'a str>,
    pub page: Option<&'a str>,
    pub server: &'a str,
    pub reason: &'a str,
    pub details: &'a str,
}

/// Files the report, unless the reporter has one open on that mod already.
pub async fn report(db: &PgPool, new: NewReport<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO mod_reports (id, reporter_id, name, sha256, page, server, reason, details) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) ON CONFLICT DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(new.reporter)
    .bind(new.name)
    .bind(new.sha256)
    .bind(new.page)
    .bind(new.server)
    .bind(new.reason)
    .bind(new.details)
    .execute(db)
    .await?;
    Ok(())
}

/// The newest 200 open (or closed) reports.
pub async fn reports(db: &PgPool, closed: bool) -> sqlx::Result<Vec<Report>> {
    sqlx::query_as(
        "SELECT r.id, r.name, r.sha256, r.page, r.server, r.reason, r.details, u.username::text AS reporter, \
             r.created_at, r.closed_at \
         FROM mod_reports r JOIN users u ON u.id = r.reporter_id \
         WHERE (r.closed_at IS NOT NULL) = $1 ORDER BY r.created_at DESC LIMIT 200",
    )
    .bind(closed)
    .fetch_all(db)
    .await
}

/// Whether the report was open.
pub async fn close_report(db: &PgPool, id: Uuid, by: Uuid) -> sqlx::Result<bool> {
    let closed = sqlx::query(
        "UPDATE mod_reports SET closed_at = now(), closed_by = $2 WHERE id = $1 AND closed_at IS NULL",
    )
    .bind(id)
    .bind(by)
    .execute(db)
    .await?
    .rows_affected();
    Ok(closed > 0)
}
