// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A profile's SQL.

use sqlx::PgPool;
use uuid::Uuid;

use super::model::{AssetCard, Row, ServerCard};
use crate::features::reachability::LISTED;
use crate::identity::user::AVATAR_URL_SQL;

/// Who someone is, by id or by username.
pub enum Key {
    Id(Uuid),
    Username(String),
}

pub async fn person(db: &PgPool, key: Key) -> sqlx::Result<Option<Row>> {
    let select = format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL_SQL} AS avatar_url, u.roles, u.created_at, u.about, \
         u.show_about, u.show_servers, u.show_assets, u.friend_requests, u.messages \
         FROM users u WHERE u.disabled_at IS NULL AND "
    );
    match key {
        Key::Id(id) => {
            sqlx::query_as::<_, Row>(&format!("{select} u.id = $1"))
                .bind(id)
                .fetch_optional(db)
                .await
        }
        Key::Username(name) => {
            sqlx::query_as::<_, Row>(&format!("{select} u.username = $1"))
                .bind(name)
                .fetch_optional(db)
                .await
        }
    }
}

/// `viewer`'s friendship with `them` (`friends`, `outgoing`, `incoming` or `none`), whether
/// `viewer` blocked them and whether they blocked `viewer`.
pub async fn standing(db: &PgPool, viewer: Uuid, them: Uuid) -> sqlx::Result<(String, bool, bool)> {
    sqlx::query_as(
        "SELECT coalesce((SELECT CASE WHEN f.accepted_at IS NOT NULL THEN 'friends' \
                 WHEN f.requester_id = $1 THEN 'outgoing' ELSE 'incoming' END \
             FROM friendships f WHERE (f.requester_id = $1 AND f.addressee_id = $2) \
                 OR (f.requester_id = $2 AND f.addressee_id = $1)), 'none'), \
         EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2), \
         EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $2 AND blocked_id = $1)",
    )
    .bind(viewer)
    .bind(them)
    .fetch_one(db)
    .await
}

/// The owner's listed servers; online as in the public list (reachable by players).
pub async fn servers(db: &PgPool, owner: Uuid) -> sqlx::Result<Vec<ServerCard>> {
    sqlx::query_as::<_, ServerCard>(&format!(
        "SELECT s.id, s.name, s.description, s.region, coalesce({LISTED}, false) AS online, \
         CASE WHEN {LISTED} THEN l.players END AS players, \
         CASE WHEN {LISTED} THEN l.max_players END AS max_players, \
         s.pictures -> 'icon' ->> 'tag' AS icon \
         FROM servers s LEFT JOIN server_leases l ON l.server_id = s.id \
         WHERE s.owner_id = $1 AND s.listed \
         ORDER BY coalesce({LISTED}, false) DESC, s.upvotes DESC, s.created_at LIMIT 50",
    ))
    .bind(owner)
    .fetch_all(db)
    .await
}

pub async fn assets(db: &PgPool, owner: Uuid) -> sqlx::Result<Vec<AssetCard>> {
    sqlx::query_as::<_, AssetCard>(
        "SELECT id, name, description, updated_at FROM assets WHERE owner_id = $1 ORDER BY updated_at DESC LIMIT 50",
    )
    .bind(owner)
    .fetch_all(db)
    .await
}
