// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// The migration that retires the Alpha and Beta channels.
const RETIRING_MIGRATION: i64 = 22;

/// A database migrated up to the one before the channels were retired, holding a release and a
/// shared session on every old channel; then that migration: only Release's and Dev's are left,
/// and the old channels are refused from then on.
pub async fn retired_channels_go(postgres: &PostgreSQL) {
    use uuid::Uuid;
    postgres.create_database("retired_channels").await.unwrap();
    let db = sqlx::PgPool::connect(&postgres.settings().url("retired_channels"))
        .await
        .unwrap();
    let migrations: Vec<_> = romevi_portal_api::MIGRATOR.iter().collect();
    for migration in migrations
        .iter()
        .filter(|migration| migration.version < RETIRING_MIGRATION)
    {
        sqlx::raw_sql(&migration.sql).execute(&db).await.unwrap();
    }
    let owner = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, username, nickname) VALUES ($1, 'tester', 'Tester')")
        .bind(owner)
        .execute(&db)
        .await
        .unwrap();
    let channels = ["release", "beta", "alpha", "dev"];
    for channel in channels {
        insert_release(&db, channel).await.unwrap();
        insert_session(&db, owner, channel).await.unwrap();
    }
    let retiring = migrations
        .iter()
        .find(|migration| migration.version == RETIRING_MIGRATION)
        .expect("the migration that retires the channels");
    sqlx::raw_sql(&retiring.sql).execute(&db).await.unwrap();

    for table in ["releases", "bench_contributions"] {
        let left: Vec<String> =
            sqlx::query_scalar(&format!("SELECT channel FROM {table} ORDER BY channel"))
                .fetch_all(&db)
                .await
                .unwrap();
        assert_eq!(left, ["dev", "release"], "{table}");
    }
    for channel in ["alpha", "beta"] {
        assert!(insert_release(&db, channel).await.is_err(), "{channel}");
        assert!(
            insert_session(&db, owner, channel).await.is_err(),
            "{channel}"
        );
    }
}

async fn insert_release(db: &sqlx::PgPool, channel: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO releases (id, product, channel, version, file_name, storage_key, size, sha256) \
         VALUES ($1, 'client', $2, '1', 'client.zip', 'releases/client', 1, sha256('x'))",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(channel)
    .execute(db)
    .await
    .map(|_| ())
}

async fn insert_session(
    db: &sqlx::PgPool,
    owner: uuid::Uuid,
    channel: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO bench_contributions (id, user_id, contribution_key, channel, build, payload) \
         VALUES ($1, $2, $3, $3, 'zip:00', '{}')",
    )
    .bind(uuid::Uuid::new_v4())
    .bind(owner)
    .bind(channel)
    .execute(db)
    .await
    .map(|_| ())
}
