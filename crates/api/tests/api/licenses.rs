// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! License keys are kept in memory after their lookup, and still stop at once when rotated or
//! deleted: on the instance that does it directly, on the others through the database's
//! notification, and while that does not arrive, after the fallback lifetime or a reconnect.

use crate::support::*;
use romevi_portal_api::platform::crypto::sha256;

/// A new server of a new owner on `env`: (owner, key, server id).
async fn licensed<'a>(env: &'a Env, ip: &str, name: &str) -> (Client<'a>, String, String) {
    let mut owner = verified(env, ip, name, &format!("{name}@example.com")).await;
    let response = owner
        .post("/api/v1/servers", json!({ "name": "Cached" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let key = response.body["license_key"].as_str().unwrap().to_owned();
    let server_id = response.body["server"]["id"].as_str().unwrap().to_owned();
    (owner, key, server_id)
}

/// A request with the key on `env` (a heartbeat without a session: `lease_lost` once the key
/// passed, `license_invalid` when it did not).
async fn with_key(env: &Env, key: &str) -> String {
    let mut game = Client::new(env, "203.0.113.30");
    game.auth = Some(format!("License {key}"));
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": uuid::Uuid::new_v4(), "players": 0 }),
        )
        .await;
    response.code().to_owned()
}

/// Whether `env`'s instance keeps the key's lookup now.
fn kept(env: &Env, key: &str) -> bool {
    let notices = &env.state.notices;
    let live_connection = notices.live().then(|| notices.connections());
    env.state
        .licenses
        .get(&sha256(key.as_bytes()), live_connection)
        .is_some()
}

pub async fn license_keys_are_kept_and_stop_at_once(env: &Env) {
    let other = second_instance(env).await;
    env.state.notices.ready().await;
    other.state.notices.ready().await;

    // A rotation on one instance stops the key on the other through the notification: kept
    // there while notifications arrive, the entry would otherwise live on.
    let (mut owner, key, server_id) = licensed(env, "10.0.23.1", "cached_rotator").await;
    assert_eq!(with_key(&other, &key).await, "lease_lost", "the key passes");
    assert!(kept(&other, &key), "and is kept");
    let response = owner
        .post(&format!("/api/v1/servers/{server_id}/license"), json!({}))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(with_key(env, &key).await, "license_invalid", "at once here");
    let other_ref = &other;
    let old_key = key.as_str();
    assert!(
        eventually(move || async move { !kept(other_ref, old_key) }).await,
        "the other instance dropped it"
    );
    assert_eq!(with_key(&other, &key).await, "license_invalid");
    // The new key works at once on both: an unknown key is never kept.
    let new_key = response.body["license_key"].as_str().unwrap().to_owned();
    assert_eq!(with_key(&other, &new_key).await, "lease_lost");
    assert_eq!(with_key(env, &new_key).await, "lease_lost");

    // A deleted server's key stops at once on the instance that deleted it.
    let (mut owner, key, server_id) = licensed(env, "10.0.23.2", "cached_deleter").await;
    assert_eq!(with_key(env, &key).await, "lease_lost");
    assert!(kept(env, &key));
    let response = owner
        .call(
            Method::DELETE,
            &format!("/api/v1/servers/{server_id}"),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    assert!(!kept(env, &key), "dropped by the deletion itself");
    assert_eq!(with_key(env, &key).await, "license_invalid");

    // While the notification connections are down, a kept key lives out its fallback lifetime
    // (a rotation elsewhere is not heard); once they are back, everything kept goes.
    let (mut owner, key, server_id) = licensed(env, "10.0.23.3", "cached_offline").await;
    assert_eq!(with_key(&other, &key).await, "lease_lost");
    sqlx::query(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
         WHERE datname = current_database() AND pid <> pg_backend_pid() AND query LIKE 'LISTEN%'",
    )
    .execute(&env.state.db)
    .await
    .unwrap();
    let (here, there) = (&env.state.notices, &other.state.notices);
    assert!(
        eventually(move || async move { !here.live() && !there.live() }).await,
        "both instances noticed the lost connection"
    );
    let response = owner
        .post(&format!("/api/v1/servers/{server_id}/license"), json!({}))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(
        with_key(&other, &key).await,
        "lease_lost",
        "inside the fallback lifetime"
    );
    other.state.notices.ready().await;
    assert!(!kept(&other, &key), "the reconnect dropped everything");
    assert_eq!(with_key(&other, &key).await, "license_invalid");
    env.state.notices.ready().await;
}
