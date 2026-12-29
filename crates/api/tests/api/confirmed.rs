// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The password again before anything dangerous.

use crate::support::*;

const PASSWORD: &str = "a long enough password";
const CHANGED: &str = "a changed long password";
const CONFIRM: &str = "/api/v1/account/confirm";

/// What `client` is told for an order of `kind`: without a server linked, `server_away` is an order
/// that was let through.
async fn ordered(client: &mut Client<'_>, server: &str, kind: &str) -> String {
    let path = format!("/api/v1/servers/{server}/panel/orders");
    let answer = client
        .post(&path, json!({ "kind": kind, "args": {} }))
        .await;
    answer.code().to_owned()
}

/// The panel's dangerous orders and its people need the session confirmed; the rest does not.
pub async fn dangerous_actions_need_the_password(env: &Env) {
    let mut owner = verified(env, "10.0.32.1", "careful", "careful@example.com").await;
    let mut helper = verified(env, "10.0.32.2", "careful_help", "help@example.com").await;
    let (_, _, server) = running_server(env, &mut owner).await;
    let people = format!("/api/v1/servers/{server}/panel/people");
    let person = format!("{people}/{}", id_of(&mut helper).await);
    let add = json!({ "username": "careful_help", "rights": ["players"] });
    let rights = json!({ "rights": ["view"] });
    let dangerous = [
        "files.write",
        "secrets.set",
        "setup.upload",
        "setup.apply",
        "console.run",
        "backups.read",
        "backups.restore",
        "backups.remove",
    ];

    for kind in dangerous {
        let told = ordered(&mut owner, &server, kind).await;
        assert_eq!(told, "confirmation_needed", "{kind}");
    }
    for kind in [
        "power.start",
        "power.stop",
        "power.restart",
        "players.kick",
        "players.ban",
        "files.read",
        "backups.list",
    ] {
        let told = ordered(&mut owner, &server, kind).await;
        assert_eq!(told, "server_away", "{kind}");
    }
    let refused = owner.post(&people, add.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    assert_eq!(refused.code(), "confirmation_needed");
    // What was refused is no action.
    let log = owner
        .get(&format!("/api/v1/servers/{server}/panel/log"))
        .await
        .body;
    assert!(!log.to_string().contains("files.write"), "{log}");

    let wrong = json!({ "password": "not the password" });
    assert_eq!(owner.post(CONFIRM, wrong).await.code(), "invalid_password");
    let told = ordered(&mut owner, &server, "files.write").await;
    assert_eq!(told, "confirmation_needed");

    confirmed(&mut owner).await;
    for kind in dangerous {
        let told = ordered(&mut owner, &server, kind).await;
        assert_eq!(told, "server_away", "{kind}");
    }
    let added = owner.post(&people, add).await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);

    // Its time over: changing and removing people asks again; who leaves is not asked.
    sqlx::query("UPDATE sessions SET confirmed_until = now() - interval '1 second'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let changed = owner.call(Method::PUT, &person, Some(rights)).await;
    assert_eq!(changed.code(), "confirmation_needed");
    let removed = owner.call(Method::DELETE, &person, None).await;
    assert_eq!(removed.code(), "confirmation_needed");
    // Who lacks the right is told that, and not asked for a password.
    let told = ordered(&mut helper, &server, "console.run").await;
    assert_eq!(told, "right_missing");
    let left = helper.call(Method::DELETE, &person, None).await;
    assert_eq!(left.status, StatusCode::NO_CONTENT, "{}", left.body);
}

/// It belongs to one session, and ends with it and with the password.
pub async fn a_confirmation_ends(env: &Env) {
    let mut owner = verified(env, "10.0.32.11", "leaving", "leaving@example.com").await;
    let (_, _, server) = running_server(env, &mut owner).await;
    confirmed(&mut owner).await;
    assert_eq!(
        ordered(&mut owner, &server, "console.run").await,
        "server_away"
    );

    // Another session of the same account is not confirmed by it.
    let mut other = Client::new(env, "10.0.32.12");
    let sign_in = json!({ "login": "leaving", "password": PASSWORD });
    let signed_in = other.post("/api/v1/auth/login", sign_in).await;
    assert_eq!(signed_in.status, StatusCode::OK, "{}", signed_in.body);
    let told = ordered(&mut other, &server, "console.run").await;
    assert_eq!(told, "confirmation_needed");

    // Signed out and in again.
    confirmed(&mut other).await;
    other.post("/api/v1/auth/logout", json!({})).await;
    let refused = other.post(CONFIRM, json!({ "password": PASSWORD })).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    let sign_in = json!({ "login": "leaving", "password": PASSWORD });
    other.post("/api/v1/auth/login", sign_in).await;
    let told = ordered(&mut other, &server, "console.run").await;
    assert_eq!(told, "confirmation_needed");

    // A changed password keeps this session, but not its confirmation.
    let change = json!({ "current_password": PASSWORD, "new_password": CHANGED });
    let changed = owner.post("/api/v1/account/password", change).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.body);
    let told = ordered(&mut owner, &server, "console.run").await;
    assert_eq!(told, "confirmation_needed");
    let old = owner.post(CONFIRM, json!({ "password": PASSWORD })).await;
    assert_eq!(old.code(), "invalid_password");
    let new = owner.post(CONFIRM, json!({ "password": CHANGED })).await;
    assert_eq!(new.status, StatusCode::OK, "{}", new.body);
    assert!(new.body["confirmed_until"].is_string(), "{}", new.body);
}

/// An account from the time of outside sign-ins, without a password: refused wherever a password
/// is asked for, until the emailed link sets one.
pub async fn accounts_without_a_password_prove_nothing(env: &Env) {
    let mut old = verified(env, "10.0.32.21", "old_account", "old@example.com").await;
    let (_, _, server) = running_server(env, &mut old).await;
    confirmed(&mut old).await;
    sqlx::query("UPDATE users SET password_hash = NULL WHERE username = 'old_account'")
        .execute(&env.state.db)
        .await
        .unwrap();

    // Not even a session that was confirmed goes on.
    let told = ordered(&mut old, &server, "console.run").await;
    assert_eq!(told, "no_password");
    for (method, path, body) in [
        (Method::POST, CONFIRM, json!({ "password": "" })),
        (
            Method::POST,
            "/api/v1/account/password",
            json!({ "new_password": CHANGED }),
        ),
        (
            Method::POST,
            "/api/v1/account/email",
            json!({ "email": "taken.over@example.com" }),
        ),
        (
            Method::DELETE,
            "/api/v1/account",
            json!({ "confirm": "old_account" }),
        ),
    ] {
        let refused = old.call(method, path, Some(body)).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(refused.code(), "no_password", "{path}");
    }

    let forgot = json!({ "email": "old@example.com" });
    old.post("/api/v1/auth/password/forgot", forgot).await;
    let reset = json!({ "token": last_link(env, "old@example.com"), "password": CHANGED });
    let set = old.post("/api/v1/auth/password/reset", reset).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.body);
    let sign_in = json!({ "login": "old_account", "password": CHANGED });
    old.post("/api/v1/auth/login", sign_in).await;
    let proved = old.post(CONFIRM, json!({ "password": CHANGED })).await;
    assert_eq!(proved.status, StatusCode::OK, "{}", proved.body);
    assert_eq!(
        ordered(&mut old, &server, "console.run").await,
        "server_away"
    );
}
