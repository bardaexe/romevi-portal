// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

use romevi_portal_api::features::telemetry::wire::{self, Batch, EntityKind, Header, Record};

pub fn telemetry_batch(server: uuid::Uuid, session: uuid::Uuid, seq: u32) -> Batch {
    let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64 * 1000;
    Batch {
        header: Header {
            server,
            session,
            seq,
            client_build: 12,
            base_unix_ms: now,
            base_session_ms: 5_000,
        },
        players: vec![(2, uuid::Uuid::new_v4())],
        records: vec![
            Record::Position {
                t: 0,
                x: 100.0,
                y: -200.0,
                z: 30.5,
                heading: 180.0,
            },
            Record::Position {
                t: 100,
                x: 100.5,
                y: -200.0,
                z: 30.5,
                heading: 181.0,
            },
            Record::Shot {
                t: 120,
                weapon: 0x1B06_D571,
                origin: [100.5, -200.0, 31.2],
                direction: [0.6, 0.8, 0.0],
            },
            Record::Hit {
                t: 121,
                entity_kind: EntityKind::Player,
                entity: 2,
                weapon: 0x1B06_D571,
                bone: 31086,
                distance: 20.0,
            },
        ],
    }
}

pub fn packed(batch: &Batch) -> Vec<u8> {
    zstd::encode_all(&wire::encode::batch(batch)[..], 3).unwrap()
}

pub async fn send_batch(game: &mut Client<'_>, body: Vec<u8>, content_type: &str) -> Answer {
    let request = game
        .request(Method::POST, "/api/v1/telemetry/batches")
        .header("content-type", content_type)
        .body(Body::from(body))
        .unwrap();
    game.send(request).await
}

pub const TELEMETRY: &str = "application/vnd.romevi.telemetry+zstd";

/// A player's game with a telemetry token for `server`; also returns the player's browser.
pub async fn telemetry_player<'a>(
    env: &'a Env,
    name: &str,
    ip: &str,
    server: &str,
) -> (Client<'a>, Client<'a>) {
    let mut browser = verified(env, ip, name, &format!("{name}@example.com")).await;
    let (access, _) = launcher_tokens(env, &mut browser, ip).await;
    let mut launcher = Client::new(env, ip);
    launcher.auth = Some(format!("Bearer {access}"));
    let token = launcher
        .post("/api/v1/launcher/telemetry", json!({ "server": server }))
        .await;
    assert_eq!(token.status, StatusCode::OK, "{}", token.body);
    assert_eq!(token.body["expires_in"], 3600);
    assert_eq!(
        token.body["url"],
        "http://localhost:5173/api/v1/telemetry/batches"
    );
    let mut game = Client::new(env, ip);
    game.auth = Some(format!("Bearer {}", token.body["token"].as_str().unwrap()));
    (browser, game)
}

pub async fn telemetry_files(env: &Env, account: &str) -> Vec<String> {
    use futures::TryStreamExt;
    let store = env.state.telemetry.as_ref().unwrap().store().clone();
    let prefix = object_store::path::Path::from(format!("telemetry/v1/account={account}"));
    store
        .list(Some(&prefix))
        .map_ok(|object| object.location.to_string())
        .try_collect()
        .await
        .unwrap()
}

pub async fn telemetry(env: &Env) {
    let mut owner = verified(env, "10.9.0.1", "server_owner", "owner@example.com").await;
    let (_server, _, server_id) = running_server(env, &mut owner).await;
    let server: uuid::Uuid = server_id.parse().unwrap();

    // A token needs a known server and the launcher's sign-in.
    let mut browser = verified(env, "10.9.0.2", "player_one", "p1@example.com").await;
    let (access, _) = launcher_tokens(env, &mut browser, "10.9.0.2").await;
    let mut launcher = Client::new(env, "10.9.0.2");
    let response = launcher
        .post("/api/v1/launcher/telemetry", json!({ "server": server_id }))
        .await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    launcher.auth = Some(format!("Bearer {access}"));
    let response = launcher
        .post(
            "/api/v1/launcher/telemetry",
            json!({ "server": uuid::Uuid::new_v4() }),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "unknown_server")
    );
    let token_response = launcher
        .post("/api/v1/launcher/telemetry", json!({ "server": server_id }))
        .await;
    assert_eq!(
        token_response.status,
        StatusCode::OK,
        "{}",
        token_response.body
    );
    let token = token_response.body["token"].as_str().unwrap().to_owned();
    let me = id_of(&mut browser).await;

    // Only a telemetry token sends: not the launcher's access token, not a join ticket.
    let session = uuid::Uuid::new_v4();
    let good = packed(&telemetry_batch(server, session, 0));
    let mut game = Client::new(env, "10.9.0.2");
    let response = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, "invalid_token")
    );
    game.auth = Some(format!("Bearer {access}"));
    let response = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, "invalid_token")
    );
    let ticket = launcher
        .post(
            "/api/v1/launcher/join",
            json!({ "audience": "ab".repeat(32) }),
        )
        .await;
    game.auth = Some(format!(
        "Bearer {}",
        ticket.body["ticket"].as_str().unwrap()
    ));
    let response = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, "invalid_token")
    );
    game.auth = Some(format!("Bearer {token}"));

    // Accepted and buffered, once: a retried batch is answered but not kept twice.
    let response = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(response.status, StatusCode::ACCEPTED, "{}", response.body);
    assert_eq!(response.body, json!({ "accepted": 4, "duplicate": false }));
    let telemetry = env.state.telemetry.as_ref().unwrap();
    assert_eq!(telemetry.buffered(), (1, 4));
    let response = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(response.body["duplicate"], true);
    assert_eq!(telemetry.buffered(), (1, 4));

    // Malformed batches are refused with a reason.
    let response = send_batch(&mut game, good.clone(), "application/octet-stream").await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "bad_content_type")
    );
    let response = send_batch(&mut game, b"not zstd".to_vec(), TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "bad_batch")
    );
    let mut bad = telemetry_batch(server, session, 1);
    bad.records.push(Record::Shot {
        t: 0,
        weapon: 1,
        origin: [0.0; 3],
        direction: [3.0, 0.0, 0.0],
    });
    let response = send_batch(&mut game, packed(&bad), TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "bad_batch")
    );
    assert!(
        response.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("record 4: shot direction"),
        "{}",
        response.body
    );
    let response = send_batch(
        &mut game,
        packed(&telemetry_batch(uuid::Uuid::new_v4(), session, 1)),
        TELEMETRY,
    )
    .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "wrong_server")
    );
    assert_eq!(telemetry.buffered(), (1, 4));

    // Size caps: the body, and what it decompresses to.
    let response = send_batch(&mut game, vec![0; 300 * 1024], TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, "too_large")
    );

    // A file per player and server per flush, under the player's prefix.
    let flushed = telemetry.flush().await.unwrap();
    assert_eq!((flushed.files, flushed.batches, flushed.records), (1, 1, 4));
    assert_eq!(telemetry.buffered(), (0, 0));
    let files = telemetry_files(env, &me).await;
    assert_eq!(files.len(), 1, "{files:?}");
    let today = time::OffsetDateTime::now_utc().date();
    let expected = format!(
        "telemetry/v1/account={me}/date={:04}-{:02}-{:02}/{server}-",
        today.year(),
        u8::from(today.month()),
        today.day()
    );
    assert!(
        files[0].starts_with(&expected) && files[0].ends_with(".parquet"),
        "{}",
        files[0]
    );
    {
        use parquet::file::reader::{FileReader, SerializedFileReader};
        let bytes = telemetry
            .store()
            .get(&object_store::path::Path::from(files[0].as_str()))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let reader = SerializedFileReader::new(bytes).unwrap();
        assert_eq!(reader.metadata().file_metadata().num_rows(), 4);
    }

    // Per-player rate limit (another player, with a fresh allowance).
    let (mut other_browser, mut other_game) =
        telemetry_player(env, "player_two", "10.9.0.3", &server_id).await;
    let other_session = uuid::Uuid::new_v4();
    let mut limited = None;
    for seq in 0..12 {
        let response = send_batch(
            &mut other_game,
            packed(&telemetry_batch(server, other_session, seq)),
            TELEMETRY,
        )
        .await;
        if response.status == StatusCode::TOO_MANY_REQUESTS {
            limited = Some(seq);
            break;
        }
        assert_eq!(response.status, StatusCode::ACCEPTED, "{}", response.body);
    }
    assert_eq!(limited, Some(8));
    assert_eq!(telemetry.buffered(), (8, 32));

    // Deleting an account deletes its telemetry: the buffered batches and its prefix.
    let response = browser
        .call(
            Method::DELETE,
            "/api/v1/account",
            Some(json!({ "confirm": "player_one", "password": "a long enough password" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let mut gone = false;
    for _ in 0..100 {
        if telemetry_files(env, &me).await.is_empty() {
            gone = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(gone, "the deleted player's telemetry is still stored");
    let other = id_of(&mut other_browser).await;
    let response = other_browser
        .call(
            Method::DELETE,
            "/api/v1/account",
            Some(json!({ "confirm": "player_two", "password": "a long enough password" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    for _ in 0..100 {
        if telemetry.buffered() == (0, 0) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(telemetry.buffered(), (0, 0));
    assert_eq!(telemetry.flush().await.unwrap().files, 0);
    assert!(telemetry_files(env, &other).await.is_empty());
}

/// The bucket unreachable: batches stay in memory up to the cap, then the oldest go.
pub async fn telemetry_unreachable(env: &Env) {
    use romevi_portal_api::features::telemetry::Telemetry;
    let mut owner = verified(env, "10.9.1.1", "down_owner", "down@example.com").await;
    let (_server, _, server_id) = running_server(env, &mut owner).await;
    let server: uuid::Uuid = server_id.parse().unwrap();
    let player: uuid::Uuid = id_of(&mut owner).await.parse().unwrap();
    let down = object_store::aws::AmazonS3Builder::new()
        .with_endpoint("http://127.0.0.1:9")
        .with_allow_http(true)
        .with_bucket_name("telemetry")
        .with_region("auto")
        .with_access_key_id("id")
        .with_secret_access_key("secret")
        .with_retry(object_store::RetryConfig {
            max_retries: 0,
            retry_timeout: std::time::Duration::from_secs(1),
            ..Default::default()
        })
        .build()
        .unwrap();
    let one = telemetry_batch(server, uuid::Uuid::new_v4(), 0).cost();
    let telemetry = Telemetry::with_store(Arc::new(down), env.state.db.clone(), one * 3);
    let session = uuid::Uuid::new_v4();
    for seq in 0..2 {
        telemetry.accept(player, telemetry_batch(server, session, seq));
    }
    let flushed = telemetry.flush().await.unwrap();
    assert_eq!((flushed.files, flushed.failed), (0, 2));
    assert_eq!(telemetry.buffered(), (2, 8));
    for seq in 2..5 {
        telemetry.accept(player, telemetry_batch(server, session, seq));
    }
    // Capped at three: the two oldest were dropped.
    assert_eq!(telemetry.buffered(), (3, 12));
}

pub async fn telemetry_disabled(env: &Env) {
    assert!(env.state.telemetry.is_none());
    let mut game = Client::new(env, "10.9.2.1");
    game.auth = Some("Bearer whatever".into());
    let response = send_batch(&mut game, vec![1, 2, 3], TELEMETRY).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::SERVICE_UNAVAILABLE, "telemetry_disabled")
    );
}
