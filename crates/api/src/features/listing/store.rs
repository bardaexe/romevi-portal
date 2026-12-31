// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The listing's SQL: the servers players can reach, one server's page, a page's picture.

use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Listing, ServerPage};
use crate::features::reachability::{LISTED, PLAYER_PORT, PUNCH, SETTLED_SECONDS};

/// Whether a server has a whitelist on that its server knows of: a build without whitelists keeps nobody
/// out, whatever is set here.
const WHITELISTED: &str = "EXISTS (SELECT 1 FROM server_whitelists w WHERE w.server_id = s.id \
     AND w.enabled AND w.taken IS NOT NULL)";

/// Every listed server players can reach now that does not report to another list, busiest first, each with the seconds until its
/// row can change with time alone.
pub async fn listed(db: &PgPool) -> sqlx::Result<Vec<Listing>> {
    sqlx::query_as::<_, Listing>(&format!(
        "SELECT s.id, s.name AS name, s.description, s.tags, u.nickname AS owner, s.owner_id, s.region, host(l.address) AS address, \
         {PLAYER_PORT} AS port, {PUNCH} AS punch, l.relayed, {WHITELISTED} AS whitelisted, l.players, l.max_players, l.game_mode, l.version, encode(l.transport_key, 'hex') AS key, s.upvotes, l.started_at AS online_since, s.pictures -> 'icon' ->> 'tag' AS icon, \
         {SETTLED_SECONDS} AS settled_seconds \
         FROM server_leases l JOIN servers s ON s.id = l.server_id JOIN users u ON u.id = s.owner_id \
         WHERE {LISTED} AND s.listed AND NOT l.unlisted AND u.disabled_at IS NULL \
         ORDER BY l.players DESC, s.upvotes DESC, l.started_at LIMIT 5000",
    ))
    .fetch_all(db)
    .await
}

/// A listed server's page, online or not.
pub async fn page(db: &PgPool, id: Uuid) -> sqlx::Result<Option<ServerPage>> {
    sqlx::query_as::<_, ServerPage>(&format!(
        "SELECT s.id, s.name AS name, u.nickname AS owner, s.owner_id, s.description, s.tags, s.region, \
         s.details, s.upvotes, s.pictures, {WHITELISTED} AS whitelisted, coalesce({LISTED}, false) AS online, \
         CASE WHEN {LISTED} THEN host(l.address) END AS address, \
         CASE WHEN {LISTED} THEN {PLAYER_PORT} END AS port, \
         CASE WHEN {LISTED} THEN {PUNCH} END AS punch, \
         CASE WHEN {LISTED} THEN l.players END AS players, \
         CASE WHEN {LISTED} THEN l.max_players END AS max_players, \
         CASE WHEN {LISTED} THEN l.version END AS version, \
         CASE WHEN {LISTED} THEN encode(l.transport_key, 'hex') END AS key, \
         CASE WHEN {LISTED} THEN l.started_at END AS online_since, \
         coalesce((SELECT max(peak) FROM server_player_hours h WHERE h.server_id = s.id \
             AND h.hour > now() - interval '24 hours'), 0) AS peak_24h \
         FROM servers s JOIN users u ON u.id = s.owner_id LEFT JOIN server_leases l ON l.server_id = s.id \
         WHERE s.id = $1 AND s.listed AND u.disabled_at IS NULL",
    ))
    .bind(id)
    .fetch_optional(db)
    .await
}

/// The tag of a listed server's picture of this kind, if it has one.
pub async fn picture_tag(db: &PgPool, id: Uuid, kind: &str) -> sqlx::Result<Option<String>> {
    let current: Option<Option<String>> = sqlx::query_scalar(
        "SELECT s.pictures -> $2 ->> 'tag' FROM servers s JOIN users u ON u.id = s.owner_id \
         WHERE s.id = $1 AND s.listed AND u.disabled_at IS NULL",
    )
    .bind(id)
    .bind(kind)
    .fetch_optional(db)
    .await?;
    Ok(current.flatten())
}
