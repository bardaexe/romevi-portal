// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use super::*;

pub async fn id_of(c: &mut Client<'_>) -> String {
    c.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub async fn befriend(a: &mut Client<'_>, b: &mut Client<'_>, b_name: &str) {
    a.post("/api/v1/friends/requests", json!({ "username": b_name }))
        .await;
    let a_id = id_of(a).await;
    let r = b
        .post(&format!("/api/v1/friends/{a_id}/accept"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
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
