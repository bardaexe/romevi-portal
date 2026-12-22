// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use sqlx::migrate::{MigrateError, Migrator};

use crate::support::*;

/// The release manifests' migration, deployed after the one with the next number.
const LATE_MIGRATION: i64 = 28;
/// The migration production had before it.
const EARLIER_MIGRATION: i64 = 29;

/// The versions `db` has, in the order they were applied.
async fn applied(db: &sqlx::PgPool) -> Vec<i64> {
    sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY installed_on")
        .fetch_all(db)
        .await
        .unwrap()
}

/// A database that has a later migration than one it lacks gets the missing one, once, with its
/// releases kept; an API whose code lacks an applied migration does not start on it.
pub async fn a_late_migration_is_applied(postgres: &PostgreSQL) {
    postgres.create_database("late_migration").await.unwrap();
    let db = sqlx::PgPool::connect(&postgres.settings().url("late_migration"))
        .await
        .unwrap();
    let all = &romevi_portal_api::MIGRATOR;
    let without = |version: i64| {
        let migrations: Vec<_> = all
            .iter()
            .filter(|migration| migration.version != version)
            .cloned()
            .collect();
        Migrator {
            migrations: migrations.into(),
            ..Migrator::DEFAULT
        }
    };
    without(LATE_MIGRATION).run(&db).await.unwrap();
    let before = applied(&db).await;
    assert!(before.contains(&EARLIER_MIGRATION) && !before.contains(&LATE_MIGRATION));
    sqlx::query(
        "INSERT INTO releases (id, product, channel, version, file_name, storage_key, size, sha256) \
         VALUES ($1, 'client', 'release', '1', 'client.zip', 'releases/client', 1, sha256('x'))",
    )
    .bind(uuid::Uuid::new_v4())
    .execute(&db)
    .await
    .unwrap();

    all.run(&db).await.unwrap();
    all.run(&db).await.unwrap();
    let versions = applied(&db).await;
    assert_eq!(versions.last(), Some(&LATE_MIGRATION));
    assert_eq!(versions.len(), all.iter().count(), "each once");
    let manifests: Vec<Option<String>> = sqlx::query_scalar("SELECT manifest FROM releases")
        .fetch_all(&db)
        .await
        .unwrap();
    assert_eq!(manifests, [None], "the release is kept, unsigned");

    let refused = without(EARLIER_MIGRATION).run(&db).await;
    assert!(matches!(
        refused,
        Err(MigrateError::VersionMissing(EARLIER_MIGRATION))
    ));
}
