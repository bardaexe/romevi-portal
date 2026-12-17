// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use super::*;

pub async fn id_of(client: &mut Client<'_>) -> String {
    client.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub async fn befriend(asker: &mut Client<'_>, friend: &mut Client<'_>, friend_name: &str) {
    asker
        .post(
            "/api/v1/friends/requests",
            json!({ "username": friend_name }),
        )
        .await;
    let a_id = id_of(asker).await;
    let response = friend
        .post(&format!("/api/v1/friends/{a_id}/accept"), json!({}))
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
}

/// A player signed in on a launcher: (browser, launcher, account id).
pub async fn launcher_player<'a>(
    env: &'a Env,
    name: &str,
    ip: &str,
) -> (Client<'a>, Client<'a>, String) {
    let mut browser = verified(env, ip, name, &format!("{name}@example.com")).await;
    let (access, _) = launcher_tokens(env, &mut browser, ip).await;
    let mut launcher = Client::new(env, ip);
    launcher.auth = Some(format!("Bearer {access}"));
    let id = id_of(&mut browser).await;
    (browser, launcher, id)
}
