// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use romevi_portal_api::features::quotas::{SERVERS_PER_ACCOUNT, UPLOAD_CAP};

use crate::assets::zip_of;
use crate::support::*;

/// The multipart boundary the uploads here use.
const BOUNDARY: &str = "romeviquotas";

/// A multipart upload of `file` as the `file` field, to the asset's versions.
fn upload(client: &Client<'_>, asset_id: &str, file: &[u8]) -> Request<Body> {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.zip\"\r\nContent-Type: application/zip\r\n\r\n"
    )
    .into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    client
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .unwrap()
}

/// Creates as many as the cap allows, then one more, which is refused `409 quota_reached`.
async fn fill_to_cap(owner: &mut Client<'_>, path: &str, cap: i64, body: impl Fn(i64) -> Value) {
    for index in 0..cap {
        let response = owner.post(path, body(index)).await;
        assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    }
    let response = owner.post(path, body(cap)).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "quota_reached"),
        "{}",
        response.body
    );
}

pub async fn quotas_are_the_same_for_everyone(env: &Env) {
    let mut owner = verified(env, "10.0.9.1", "quotas", "quotas@example.com").await;
    crate::assets::grant_developer(env, "quotas").await;
    // Plans are gone from the database too (migration 24).
    let leftovers: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns WHERE table_schema = 'public' \
         AND (table_name = 'plans' OR (table_name = 'users' AND column_name = 'plan_id'))",
    )
    .fetch_one(&env.state.db)
    .await
    .unwrap();
    assert_eq!(leftovers, 0, "plans and users.plan_id are dropped");
    let me = owner.get("/api/v1/auth/me").await;
    assert!(me.body["user"].get("plan_id").is_none(), "{}", me.body);

    let quotas = owner.get("/api/v1/quotas").await;
    assert_eq!(quotas.status, StatusCode::OK, "{}", quotas.body);
    assert_eq!(quotas.body["limits"]["servers"], SERVERS_PER_ACCOUNT);
    assert_eq!(quotas.body["limits"]["upload_bytes"], UPLOAD_CAP as i64);
    for field in ["servers", "assets", "asset_bytes", "online_servers"] {
        assert_eq!(quotas.body["usage"][field], 0, "{field}");
    }

    fill_to_cap(
        &mut owner,
        "/api/v1/servers",
        SERVERS_PER_ACCOUNT,
        |index| json!({ "name": format!("Server {index}") }),
    )
    .await;
    let usage = owner.get("/api/v1/quotas").await.body["usage"].clone();
    assert_eq!(usage["servers"], SERVERS_PER_ACCOUNT);

    let asset = owner
        .post(
            "/api/v1/assets",
            json!({ "name": "quota", "description": "" }),
        )
        .await;
    assert_eq!(asset.status, StatusCode::CREATED, "{}", asset.body);
    let asset_id = asset.body["id"].as_str().unwrap().to_owned();
    let package = zip_of(&[
        ("quota/manifest.lua", "server_script 'server.lua'\n"),
        ("quota/server.lua", "print('kept')"),
    ]);
    let request = upload(&owner, &asset_id, &package);
    let response = owner.send(request).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);

    // One byte past the upload cap is too large.
    let oversized = vec![0u8; UPLOAD_CAP + 1];
    let request = upload(&owner, &asset_id, &oversized);
    let response = owner.send(request).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
        "{}",
        response.body
    );
}
