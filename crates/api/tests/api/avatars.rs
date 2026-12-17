// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn avatars(env: &Env) {
    let picture = |width: u32, height: u32| {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgb8(width, height)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        bytes
    };
    // An unconfirmed email cannot upload one.
    let mut fresh = register(env, "10.0.9.1", "newface", "newface@example.com").await;
    assert_ne!(
        upload_avatar(&mut fresh, &picture(64, 64)).await.status,
        StatusCode::OK
    );

    let mut user = verified(env, "10.0.9.2", "pictured", "pictured@example.com").await;
    assert_eq!(
        user.get("/api/v1/auth/me").await.body["user"]["avatar_url"],
        Value::Null
    );
    let bad = upload_avatar(&mut user, b"definitely not a picture").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.body);

    let up = upload_avatar(&mut user, &picture(640, 480)).await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.body);
    let first = up.body["avatar_url"].as_str().unwrap().to_owned();
    assert_eq!(
        user.get("/api/v1/auth/me").await.body["user"]["avatar_url"],
        first.as_str()
    );
    let (status, kind, png) = fetch(env, &first).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/png"));
    let shown = image::load_from_memory(&png).unwrap();
    assert_eq!((shown.width(), shown.height()), (256, 256));
    // Public pictures may be shown by other origins (the launcher's window); the rest of the API
    // only by this site.
    assert_eq!(resource_policy(env, &first).await, "cross-origin");
    assert_eq!(
        resource_policy(env, "/api/v1/public/servers").await,
        "same-origin"
    );

    // A new picture gets a new address; the old one is gone.
    let second = upload_avatar(&mut user, &picture(100, 300)).await.body["avatar_url"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(first, second);
    assert_eq!(fetch(env, &first).await.0, StatusCode::NOT_FOUND);
    assert_eq!(fetch(env, &second).await.0, StatusCode::OK);
    assert!(
        !fetch(env, "/api/v1/public/avatars/not-a-user/0123456789abcdef")
            .await
            .0
            .is_success()
    );

    // An admin can take it down; the owner can upload again and remove it themselves.
    let mut admin = verified(env, "10.0.9.3", "moderator", "moderator@example.com").await;
    sqlx::query("UPDATE users SET roles = '{admin}' WHERE username = 'moderator'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let listed = admin.get("/api/v1/admin/users?q=pictured").await;
    assert_eq!(listed.body[0]["avatar_url"], second.as_str());
    let uid = listed.body[0]["id"].as_str().unwrap().to_owned();
    let response = admin
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{uid}"),
            Some(json!({ "remove_avatar": true })),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(
        user.get("/api/v1/auth/me").await.body["user"]["avatar_url"],
        Value::Null
    );
    assert_eq!(fetch(env, &second).await.0, StatusCode::NOT_FOUND);
    let again = upload_avatar(&mut user, &picture(50, 50)).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.body);
    let removed = user
        .call(Method::DELETE, "/api/v1/account/avatar", None)
        .await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
    assert_eq!(removed.body["avatar_url"], Value::Null);
}
