// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// The probe's claims and results, on a database no API instance runs against (so no probe loop
/// claims anything meanwhile).
pub async fn probe_claims(postgres: &PostgreSQL) {
    use romevi_portal_api::features::reachability::{Due, claim, record};
    use uuid::Uuid;
    postgres.create_database("claims").await.unwrap();
    let db = sqlx::PgPool::connect(&postgres.settings().url("claims"))
        .await
        .unwrap();
    romevi_portal_api::MIGRATOR.run(&db).await.unwrap();
    let owner = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, username, nickname) VALUES ($1, 'claimer', 'Claimer')")
        .bind(owner)
        .execute(&db)
        .await
        .unwrap();
    // (probed so many seconds ago, or never; expires in so many seconds)
    let leases: [(Option<f64>, f64); 5] = [
        (None, 60.0),
        (None, 60.0),
        (Some(120.0), 60.0),
        (Some(10.0), 60.0),
        (None, -1.0),
    ];
    let mut ids = Vec::new();
    for (i, (probed, expires)) in leases.iter().enumerate() {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO servers (id, owner_id, name, license_hash, license_prefix) \
             VALUES ($1, $2, $3, sha256(convert_to($3, 'UTF8')), 'romevi_sk_x')",
        )
        .bind(id)
        .bind(owner)
        .bind(format!("Server {i}"))
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO server_leases (server_id, instance_id, address, port, hostname, game_mode, version, \
                 expires_at, probed_at) \
             VALUES ($1, $1, $2::inet, 46060, '', '', '', now() + make_interval(secs => $3), \
                 now() - make_interval(secs => $4))",
        )
        .bind(id)
        .bind(format!("198.51.100.{i}"))
        .bind(expires)
        .bind(probed)
        .execute(&db)
        .await
        .unwrap();
        ids.push(id);
    }

    // Two instances claiming at once share the leases due (never probed, or not for 50 seconds,
    // and live); none is claimed twice. Each also learns when the next lease is due: the one
    // probed 10 seconds ago, in 40.
    let (first_claim, second_claim) = tokio::join!(claim(&db, 2), claim(&db, 2));
    let (first_claim, second_claim) = (first_claim.unwrap(), second_claim.unwrap());
    for next_in in [first_claim.next_in, second_claim.next_in] {
        let next_in = next_in.expect("a lease waits");
        assert!(
            next_in > std::time::Duration::ZERO && next_in <= std::time::Duration::from_secs(40),
            "{next_in:?}"
        );
    }
    let mut claimed: Vec<Uuid> = first_claim
        .due
        .into_iter()
        .chain(second_claim.due)
        .map(|claim| claim.server_id)
        .collect();
    claimed.sort();
    let mut due = vec![ids[0], ids[1], ids[2]];
    due.sort();
    assert_eq!(claimed, due);
    let none_due = claim(&db, 32).await.unwrap();
    assert!(none_due.due.is_empty(), "claimed for 50 seconds");
    assert!(none_due.next_in.is_some());
    sqlx::query(
        "UPDATE server_leases SET probed_at = now() - interval '120 seconds' WHERE server_id = $1",
    )
    .bind(ids[3])
    .execute(&db)
    .await
    .unwrap();
    let again = claim(&db, 32).await.unwrap().due;
    let probed = |id: Uuid, address: &str, port: i32, key: Option<Vec<u8>>| Due {
        server_id: id,
        address: address.to_owned(),
        port,
        version: String::new(),
        transport_key: key,
    };
    assert_eq!(again, vec![probed(ids[3], "198.51.100.3", 46060, None)]);

    // A result is stored only on the lease probed (same address, port and key); success sets
    // reachable_at, failure keeps it and says why.
    let reachable_at = |id: Uuid| {
        let db = db.clone();
        async move {
            sqlx::query_as::<_, (Option<time::OffsetDateTime>, Option<String>)>(
                "SELECT reachable_at, probe_error FROM server_leases WHERE server_id = $1",
            )
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap()
        }
    };
    let lease = probed(ids[0], "198.51.100.0", 46060, None);
    for other in [
        probed(ids[0], "198.51.100.0", 46061, None),
        probed(ids[0], "198.51.100.9", 46060, None),
        probed(ids[0], "198.51.100.0", 46060, Some(vec![7; 32])),
    ] {
        assert!(!record(&db, &other, Ok(())).await.unwrap());
    }
    assert_eq!(reachable_at(ids[0]).await, (None, None));
    assert!(record(&db, &lease, Ok(())).await.unwrap(), "listed now");
    let (first, error) = reachable_at(ids[0]).await;
    assert!(first.is_some() && error.is_none());
    assert!(
        !record(&db, &lease, Ok(())).await.unwrap(),
        "already listed"
    );
    assert!(!record(&db, &lease, Err("timed out")).await.unwrap());
    let (after, error) = reachable_at(ids[0]).await;
    assert!(after.is_some() && after >= first);
    assert_eq!(error.as_deref(), Some("timed out"));

    // A protocol 17 lease is claimed with its version and key, and its result is stored only
    // while it still has that key.
    sqlx::query(
        "UPDATE server_leases SET version = '17', transport_key = $2, probed_at = NULL WHERE server_id = $1",
    )
    .bind(ids[1])
    .bind(&[9u8; 32][..])
    .execute(&db)
    .await
    .unwrap();
    let claimed = claim(&db, 32).await.unwrap().due;
    let quic = Due {
        version: "17".into(),
        ..probed(ids[1], "198.51.100.1", 46060, Some(vec![9; 32]))
    };
    assert_eq!(claimed, vec![quic.clone()]);
    assert!(
        !record(&db, &probed(ids[1], "198.51.100.1", 46060, None), Ok(()))
            .await
            .unwrap()
    );
    assert!(!record(&db, &quic, Err("identity mismatch")).await.unwrap());
    assert_eq!(
        reachable_at(ids[1]).await.1.as_deref(),
        Some("identity mismatch")
    );
    assert!(record(&db, &quic, Ok(())).await.unwrap(), "listed now");

    // No live lease: nothing due, and nothing to wait for (the loop parks).
    sqlx::query("UPDATE server_leases SET expires_at = now() - interval '1 second'")
        .execute(&db)
        .await
        .unwrap();
    let idle = claim(&db, 32).await.unwrap();
    assert!(idle.due.is_empty());
    assert_eq!(idle.next_in, None);
    db.close().await;
}
