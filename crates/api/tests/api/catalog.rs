// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn catalog_search(env: &Env) {
    let data = content_catalog();
    let mut c = Client::new(env, "10.8.0.1");
    let peds = data["peds"].as_array().unwrap();

    // Without a query: the kind in its own order, the same rows as the site's page files.
    let first = c.get("/api/v1/catalog/peds").await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["kind"], "peds");
    assert_eq!(first.body["total"], peds.len());
    assert_eq!(first.body["size"], 60);
    assert_eq!(first.body["page"], 1);
    assert_eq!(first.body["pages"], peds.len().div_ceil(60));
    let row = |e: &Value| {
        let mut out = serde_json::Map::new();
        for k in [
            "name",
            "hash",
            "joaat",
            "display_name",
            "class",
            "character",
            "image",
        ] {
            if let Some(v) = e.get(k).filter(|v| k == "name" || !v.is_null()) {
                out.insert(k.to_owned(), v.clone());
            }
        }
        Value::Object(out)
    };
    assert_eq!(first.body["items"][0], row(&peds[0]));
    assert_eq!(first.body["items"].as_array().unwrap().len(), 60);
    assert!(first.body["items"][0].get("stats").is_none());
    // Cached for an hour, and unchanged until the docs site publishes other docs.
    assert_eq!(first.headers["cache-control"], "public, max-age=3600");
    // Readable from the docs site's pages, another origin.
    assert_eq!(first.headers["access-control-allow-origin"], "*");
    assert_eq!(
        first.headers["cross-origin-resource-policy"],
        "cross-origin"
    );
    let etag = first.headers["etag"].to_str().unwrap().to_owned();
    let again = c
        .send(
            c.request(Method::GET, "/api/v1/catalog/peds?page=2")
                .header("if-none-match", &etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.headers["etag"], etag.as_str());
    assert_eq!(again.headers["access-control-allow-origin"], "*");
    assert_eq!(
        again.headers["cross-origin-resource-policy"],
        "cross-origin"
    );

    // A middle page, the last page, past the end.
    let pages = peds.len().div_ceil(60);
    let middle = c.get("/api/v1/catalog/peds?page=2").await;
    assert_eq!(middle.body["items"][0], row(&peds[60]));
    let last = c.get(&format!("/api/v1/catalog/peds?page={pages}")).await;
    assert_eq!(
        last.body["items"].as_array().unwrap().len(),
        peds.len() - (pages - 1) * 60
    );
    let past = c
        .get(&format!("/api/v1/catalog/peds?page={}", pages + 1))
        .await;
    assert_eq!(past.status, StatusCode::OK);
    assert_eq!(past.body["items"], json!([]));
    assert_eq!(past.body["pages"], pages);
    let small = c.get("/api/v1/catalog/peds?size=7&page=3").await;
    assert_eq!(small.body["items"][0], row(&peds[14]));
    assert_eq!(small.body["pages"], peds.len().div_ceil(7));

    // A query of any length, over everything: one letter, a name, a display name, both hashes.
    let one = c.get("/api/v1/catalog/peds?q=a").await;
    assert!(one.body["total"].as_u64().unwrap() > 60);
    let empty = c.get("/api/v1/catalog/peds?q=").await;
    assert_eq!(empty.body["total"], peds.len());
    let named = peds.iter().find(|p| p["name"].is_string()).unwrap();
    let name = named["name"].as_str().unwrap();
    let by_name = c.get(&format!("/api/v1/catalog/peds?q={name}")).await;
    assert_eq!(by_name.body["items"][0]["name"], name);
    for hash in [
        named["hash"].as_str().unwrap(),
        named["joaat"].as_str().unwrap(),
    ] {
        let by_hash = c
            .get(&format!("/api/v1/catalog/peds?q={}", hash.to_lowercase()))
            .await;
        assert_eq!(by_hash.body["items"][0]["name"], name, "{hash}");
    }
    let vehicles = data["vehicles"].as_array().unwrap();
    let shown = vehicles
        .iter()
        .find(|v| v["display_name"].is_string())
        .unwrap();
    let display = shown["display_name"].as_str().unwrap();
    let by_display = c
        .get(&format!(
            "/api/v1/catalog/vehicles?q={}",
            url::form_urlencoded::byte_serialize(display.as_bytes()).collect::<String>()
        ))
        .await;
    assert!(
        by_display.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["display_name"] == display),
        "{display}"
    );

    // Filters: a class, pictures.
    let class = peds[0]["class"].as_str().unwrap();
    let in_class = c
        .get(&format!(
            "/api/v1/catalog/peds?class={}",
            url::form_urlencoded::byte_serialize(class.as_bytes()).collect::<String>()
        ))
        .await;
    let count = peds.iter().filter(|p| p["class"] == class).count();
    assert_eq!(in_class.body["total"], count);
    let pictured = c.get("/api/v1/catalog/peds?pictures=1&size=100").await;
    let with = peds.iter().filter(|p| p["image"].is_string()).count();
    assert_eq!(pictured.body["total"], with);
    assert!(
        pictured.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["image"].is_string())
    );

    // Objects: names, by one letter, by part of a name, by key; 100 a page.
    let mut o = Client::new(env, "10.8.0.2");
    let objects = o.get("/api/v1/catalog/objects").await;
    if objects.status == StatusCode::OK {
        assert_eq!(objects.body["size"], 100);
        let name = objects.body["items"][0].as_str().unwrap().to_owned();
        let letter = o.get("/api/v1/catalog/objects?q=z&page=2").await;
        assert!(letter.body["total"].as_u64().unwrap() > 100);
        assert!(
            letter.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|n| n.as_str().unwrap().contains('z'))
        );
        let part = o.get("/api/v1/catalog/objects?q=chair").await;
        assert!(part.body["total"].as_u64().unwrap() > 0);
        let key = format!(
            "0x{:016X}",
            romevi_portal_api::features::docs::model_key(&name)
        );
        let by_key = o.get(&format!("/api/v1/catalog/objects?q={key}")).await;
        assert_eq!(by_key.body["items"], json!([name]));
        let hash = format!("0x{:08x}", romevi_portal_api::features::docs::joaat(&name));
        let by_hash = o.get(&format!("/api/v1/catalog/objects?q={hash}")).await;
        assert!(
            by_hash.body["items"]
                .as_array()
                .unwrap()
                .contains(&json!(name))
        );
    }

    // Bad parameters in the API's error shape, an unknown kind.
    let mut b = Client::new(env, "10.8.0.3");
    for bad in [
        "size=0",
        "size=101",
        "page=0",
        "page=x",
        "pictures=2",
        &format!("q={}", "a".repeat(65)),
    ] {
        let answer = b.get(&format!("/api/v1/catalog/peds?{bad}")).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(answer.code(), "bad_parameter", "{bad}");
        assert_eq!(answer.headers["access-control-allow-origin"], "*", "{bad}");
    }
    assert_eq!(
        b.get("/api/v1/catalog/peds?size=100").await.status,
        StatusCode::OK
    );
    let unknown = b.get("/api/v1/catalog/boats").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.code(), "not_found");
    assert_eq!(unknown.headers["access-control-allow-origin"], "*");
    assert_eq!(
        unknown.headers["cross-origin-resource-policy"],
        "cross-origin"
    );
    // Other routes stay closed to other origins.
    let elsewhere = b.get("/api/v1/nothing-here").await;
    assert!(
        elsewhere
            .headers
            .get("access-control-allow-origin")
            .is_none()
    );
    assert_eq!(
        elsewhere.headers["cross-origin-resource-policy"],
        "same-origin"
    );

    // Its own limit, by address: several page turns pass, a flood does not.
    let mut l = Client::new(env, "10.8.0.4");
    for _ in 0..30 {
        assert_eq!(
            l.get("/api/v1/catalog/weapons?q=a").await.status,
            StatusCode::OK
        );
    }
    let mut limited = false;
    for _ in 0..80 {
        let answer = l.get("/api/v1/catalog/weapons?q=a").await;
        if answer.status == StatusCode::TOO_MANY_REQUESTS {
            assert_eq!(answer.headers["access-control-allow-origin"], "*");
            limited = true;
            break;
        }
    }
    assert!(limited, "the catalog limit applies");
    assert_eq!(
        Client::new(env, "10.8.0.5")
            .get("/api/v1/catalog/weapons")
            .await
            .status,
        StatusCode::OK
    );
}
