// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn server_pages(env: &Env) {
    let mut owner = verified(env, "10.0.10.1", "pageowner", "pageowner@example.com").await;
    let (icon, banner) = (jpeg(300, 300), jpeg(900, 300));
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let path = format!("/api/v1/servers/{server_id}");

    // The owner sets the page in the portal.
    let page = json!({
        "name": "Leonida Free Roam",
        "description": "Cruise Leonida with friends.",
        "tags": ["Freeroam"],
        "region": "de",
        "details": [{ "label": "Discord", "value": "https://discord.gg/example" }, { "label": "<b>Rules</b>", "value": "<script>alert(1)</script>" }],
    });
    let response = owner.call(Method::PATCH, &path, Some(page)).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(
        (
            response.body["region"].as_str(),
            response.body["details"][0]["label"].as_str()
        ),
        (Some("DE"), Some("Discord"))
    );

    // Each picture is drawn again at its size; anything but a picture is refused, and only the
    // owner may change one.
    assert_eq!(
        put_picture(
            &mut owner,
            &server_id,
            "icon",
            b"<svg onload=alert(1)>".to_vec()
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put_picture(&mut owner, &server_id, "logo", icon.clone())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put_picture(&mut owner, &server_id, "background", banner.clone())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let mut stranger = verified(env, "10.0.10.2", "pagestranger", "pagestranger@example.com").await;
    assert_eq!(
        put_picture(&mut stranger, &server_id, "icon", icon.clone())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let response = put_picture(&mut owner, &server_id, "icon", icon.clone()).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(response.body["icon_url"].is_string());
    assert_eq!(
        put_picture(&mut owner, &server_id, "banner", banner.clone())
            .await
            .status,
        StatusCode::OK
    );

    // The list carries the icon only; the page carries everything, as plain text.
    let mut anyone = Client::new(env, "10.0.10.9");
    game.post(
        "/api/v1/game/heartbeat",
        json!({ "instance_id": instance, "players": 5, "max_players": 8 }),
    )
    .await;
    let entry = anyone.get("/api/v1/public/servers").await.body["servers"][0].clone();
    assert_eq!(
        entry["name"], "Leonida Free Roam",
        "the name the owner set, not the one in server.toml"
    );
    assert!(entry.get("banner_url").is_none());
    assert_eq!(entry["region"], "DE", "the country, upper-case");
    let icon_url = entry["icon_url"].as_str().unwrap().to_owned();
    let (status, kind, png) = fetch(env, &icon_url).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/png"));
    assert_eq!(image::load_from_memory(&png).unwrap().width(), 192);
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(page.status, StatusCode::OK, "{}", page.body);
    assert_eq!(
        (
            page.body["region"].as_str(),
            page.body["peak_24h"].as_i64(),
            page.body["players"].as_i64()
        ),
        (Some("DE"), Some(5), Some(5))
    );
    assert_eq!(page.body["tags"], json!(["freeroam"]));
    assert_eq!(
        page.body["details"][1]["value"], "<script>alert(1)</script>",
        "stored as text; the website escapes it"
    );
    let banner_url = page.body["banner_url"].as_str().unwrap().to_owned();
    let (status, kind, jpg) = fetch(env, &banner_url).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/jpeg"));
    assert_eq!(image::load_from_memory(&jpg).unwrap().height(), 300);

    // A server restart changes nothing of the page, whatever its server.toml says.
    let restart = json!({ "instance_id": instance, "port": 46060, "hostname": "Other", "max_players": 8, "key": "abababababababababababababababababababababababababababababababab", "page": { "description": "from cfg", "pictures": {} } });
    assert_eq!(
        game.post("/api/v1/game/session", restart).await.status,
        StatusCode::OK
    );
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(
        (
            page.body["name"].as_str(),
            page.body["description"].as_str()
        ),
        (
            Some("Leonida Free Roam"),
            Some("Cruise Leonida with friends.")
        )
    );
    assert_eq!(fetch(env, &banner_url).await.0, StatusCode::OK);

    // A replaced picture is gone; a removed one too.
    let response = put_picture(&mut owner, &server_id, "banner", jpeg(1200, 400)).await;
    assert_ne!(
        response.body["banner_url"].as_str(),
        Some(banner_url.as_str())
    );
    assert_eq!(fetch(env, &banner_url).await.0, StatusCode::NOT_FOUND);
    let response = owner
        .call(Method::DELETE, &format!("{path}/pictures/banner"), None)
        .await;
    assert_eq!(
        (response.status, response.body["banner_url"].clone()),
        (StatusCode::OK, Value::Null)
    );
    assert_eq!(fetch(env, &icon_url).await.0, StatusCode::OK);

    // Deceptive text and unknown countries are refused.
    let response = owner
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "description": "innocent\u{202e}txt.exe" })),
        )
        .await;
    assert_eq!(response.code(), "invalid_description");
    for region in ["moon", "eu-west", "EU"] {
        let response = owner
            .call(Method::PATCH, &path, Some(json!({ "region": region })))
            .await;
        assert_eq!(response.code(), "invalid_region", "{region}");
    }
    let response = owner
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "details": [{ "label": "", "value": "x" }] })),
        )
        .await;
    assert_eq!(response.code(), "invalid_detail_label");

    // Unlisted: no page and no pictures.
    owner
        .call(Method::PATCH, &path, Some(json!({ "listed": false })))
        .await;
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}/page"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(fetch(env, &icon_url).await.0, StatusCode::NOT_FOUND);
}
