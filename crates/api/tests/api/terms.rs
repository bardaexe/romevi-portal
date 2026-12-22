// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;
use romevi_portal_api::identity::terms::TERMS_VERSION;

/// The versions `username` agreed to, oldest first, each kept with a time of the last minute.
async fn agreed(env: &Env, username: &str) -> Vec<i32> {
    sqlx::query_scalar(
        "SELECT version FROM terms_acceptances t JOIN users u ON u.id = t.user_id \
         WHERE u.username = $1 AND accepted_at BETWEEN now() - interval '1 minute' AND now() \
         ORDER BY version",
    )
    .bind(username)
    .fetch_all(&env.state.db)
    .await
    .unwrap()
}

async fn due(client: &mut Client<'_>) -> Value {
    client.get("/api/v1/auth/me").await.body["user"]["terms_due"].clone()
}

/// Sign-up needs the terms the person was shown; the version and time are kept.
pub async fn terms_at_sign_up(env: &Env) {
    let mut person = Client::new(env, "10.4.0.1");
    let form = |terms: Value| {
        json!({ "username": "reader", "email": "reader@example.com", "nickname": "Reader",
            "password": "a long enough password", "adult": true, "terms": terms })
    };
    for (terms, status, code) in [
        (Value::Null, StatusCode::BAD_REQUEST, "terms_not_accepted"),
        (
            json!(TERMS_VERSION - 1),
            StatusCode::CONFLICT,
            "terms_changed",
        ),
        (
            json!(TERMS_VERSION + 1),
            StatusCode::CONFLICT,
            "terms_changed",
        ),
    ] {
        let answer = person.post("/api/v1/auth/register", form(terms)).await;
        assert_eq!(
            (answer.status, answer.code()),
            (status, code),
            "{}",
            answer.body
        );
    }
    assert_eq!(
        person.get("/api/v1/auth/me").await.body["user"],
        Value::Null
    );
    let answer = person
        .post("/api/v1/auth/register", form(json!(TERMS_VERSION)))
        .await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    assert_eq!(answer.body["user"]["terms_due"], false);
    assert_eq!(agreed(env, "reader").await, [TERMS_VERSION]);
}

/// An account from before the terms (or their current version) works, is told they are due, and
/// makes no server until it agreed.
pub async fn terms_for_older_accounts(env: &Env) {
    let mut owner = verified(env, "10.4.0.2", "oldtimer", "old@example.com").await;
    let made = owner
        .post("/api/v1/servers", json!({ "name": "Before" }))
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let id = made.body["server"]["id"].as_str().unwrap().to_owned();
    // As if they had agreed to an older version only.
    sqlx::query("UPDATE terms_acceptances SET version = $1")
        .bind(TERMS_VERSION - 1)
        .execute(&env.state.db)
        .await
        .unwrap();
    assert_eq!(due(&mut owner).await, true);

    let refused = owner
        .post("/api/v1/servers", json!({ "name": "After" }))
        .await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::FORBIDDEN, "terms_not_accepted"),
        "{}",
        refused.body
    );
    // What they have goes on, and a leaked key can still be replaced.
    assert_eq!(owner.get("/api/v1/servers").await.status, StatusCode::OK);
    let rotated = owner
        .post(&format!("/api/v1/servers/{id}/license"), json!({}))
        .await;
    assert_eq!(rotated.status, StatusCode::OK, "{}", rotated.body);

    let stale = json!({ "version": TERMS_VERSION - 1 });
    let answer = owner.post("/api/v1/account/terms", stale).await;
    assert_eq!(answer.code(), "terms_changed", "{}", answer.body);
    // Twice is as good as once.
    for _ in 0..2 {
        let version = json!({ "version": TERMS_VERSION });
        let answer = owner.post("/api/v1/account/terms", version).await;
        assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    }
    assert_eq!(due(&mut owner).await, false);
    // The older agreement stays on record.
    assert_eq!(
        agreed(env, "oldtimer").await,
        [TERMS_VERSION - 1, TERMS_VERSION]
    );
    let made = owner
        .post("/api/v1/servers", json!({ "name": "After" }))
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);

    let mut nobody = Client::new(env, "10.4.0.3");
    let version = json!({ "version": TERMS_VERSION });
    let answer = nobody.post("/api/v1/account/terms", version).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{}", answer.body);
}
