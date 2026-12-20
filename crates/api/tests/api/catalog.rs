// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn catalog_search(env: &Env) {
    let data = content_catalog();
    let mut client = Client::new(env, "10.8.0.1");
    let peds = data["peds"].as_array().unwrap();

    // Without a query: the kind in its own order, the same rows as the site's page files.
    let first = client.get("/api/v1/catalog/peds").await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["kind"], "peds");
    assert_eq!(first.body["total"], peds.len());
    assert_eq!(first.body["size"], 60);
    assert_eq!(first.body["page"], 1);
    assert_eq!(first.body["pages"], peds.len().div_ceil(60));
    let row = |entry: &Value| {
        let mut result = serde_json::Map::new();
        for key in [
            "name",
            "hash",
            "joaat",
            "display_name",
            "class",
            "character",
            "image",
        ] {
            if let Some(value) = entry
                .get(key)
                .filter(|value| key == "name" || !value.is_null())
            {
                result.insert(key.to_owned(), value.clone());
            }
        }
        Value::Object(result)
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
    let again = client
        .send(
            client
                .request(Method::GET, "/api/v1/catalog/peds?page=2")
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
    let middle = client.get("/api/v1/catalog/peds?page=2").await;
    assert_eq!(middle.body["items"][0], row(&peds[60]));
    let last = client
        .get(&format!("/api/v1/catalog/peds?page={pages}"))
        .await;
    assert_eq!(
        last.body["items"].as_array().unwrap().len(),
        peds.len() - (pages - 1) * 60
    );
    let past = client
        .get(&format!("/api/v1/catalog/peds?page={}", pages + 1))
        .await;
    assert_eq!(past.status, StatusCode::OK);
    assert_eq!(past.body["items"], json!([]));
    assert_eq!(past.body["pages"], pages);
    let small = client.get("/api/v1/catalog/peds?size=7&page=3").await;
    assert_eq!(small.body["items"][0], row(&peds[14]));
    assert_eq!(small.body["pages"], peds.len().div_ceil(7));

    // A query of any length, over everything: one letter, a name, a display name, both hashes.
    let one = client.get("/api/v1/catalog/peds?q=a").await;
    assert!(one.body["total"].as_u64().unwrap() > 60);
    let empty = client.get("/api/v1/catalog/peds?q=").await;
    assert_eq!(empty.body["total"], peds.len());
    let named = peds.iter().find(|ped| ped["name"].is_string()).unwrap();
    let name = named["name"].as_str().unwrap();
    let by_name = client.get(&format!("/api/v1/catalog/peds?q={name}")).await;
    assert_eq!(by_name.body["items"][0]["name"], name);
    for hash in [
        named["hash"].as_str().unwrap(),
        named["joaat"].as_str().unwrap(),
    ] {
        let by_hash = client
            .get(&format!("/api/v1/catalog/peds?q={}", hash.to_lowercase()))
            .await;
        assert_eq!(by_hash.body["items"][0]["name"], name, "{hash}");
    }
    let vehicles = data["vehicles"].as_array().unwrap();
    let shown = vehicles
        .iter()
        .find(|variant| variant["display_name"].is_string())
        .unwrap();
    let display = shown["display_name"].as_str().unwrap();
    let by_display = client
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
            .any(|variant| variant["display_name"] == display),
        "{display}"
    );

    // Filters: a class, pictures.
    let class = peds[0]["class"].as_str().unwrap();
    let in_class = client
        .get(&format!(
            "/api/v1/catalog/peds?class={}",
            url::form_urlencoded::byte_serialize(class.as_bytes()).collect::<String>()
        ))
        .await;
    let count = peds.iter().filter(|ped| ped["class"] == class).count();
    assert_eq!(in_class.body["total"], count);
    let pictured = client.get("/api/v1/catalog/peds?pictures=1&size=100").await;
    let with = peds.iter().filter(|ped| ped["image"].is_string()).count();
    assert_eq!(pictured.body["total"], with);
    assert!(
        pictured.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|ped| ped["image"].is_string())
    );

    // Objects: names, by one letter, by part of a name, by key; 100 a page.
    let mut objects_client = Client::new(env, "10.8.0.2");
    let objects = objects_client.get("/api/v1/catalog/objects").await;
    if objects.status == StatusCode::OK {
        assert_eq!(objects.body["size"], 100);
        let name = objects.body["items"][0].as_str().unwrap().to_owned();
        let letter = objects_client
            .get("/api/v1/catalog/objects?q=z&page=2")
            .await;
        assert!(letter.body["total"].as_u64().unwrap() > 100);
        assert!(
            letter.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|name| name.as_str().unwrap().contains('z'))
        );
        let part = objects_client.get("/api/v1/catalog/objects?q=chair").await;
        assert!(part.body["total"].as_u64().unwrap() > 0);
        let key = format!(
            "0x{:016X}",
            romevi_portal_api::features::docs::model_key(&name)
        );
        let by_key = objects_client
            .get(&format!("/api/v1/catalog/objects?q={key}"))
            .await;
        assert_eq!(by_key.body["items"], json!([name]));
        let hash = format!("0x{:08x}", romevi_portal_api::features::docs::joaat(&name));
        let by_hash = objects_client
            .get(&format!("/api/v1/catalog/objects?q={hash}"))
            .await;
        assert!(
            by_hash.body["items"]
                .as_array()
                .unwrap()
                .contains(&json!(name))
        );
    }

    // Hair, make-up and tattoos: name rows, 100 a page, filtered by the kind of style.
    if let Some(styles) = data["styles"].as_array() {
        let mut styles_client = Client::new(env, "10.8.1.4");
        let all = styles_client.get("/api/v1/catalog/styles").await;
        assert_eq!(all.status, StatusCode::OK, "{}", all.body);
        assert_eq!(all.body["size"], 100);
        assert_eq!(all.body["total"], styles.len());
        let tattoos = styles_client
            .get("/api/v1/catalog/styles?class=Tattoos")
            .await;
        let counted = styles
            .iter()
            .filter(|entry| entry["class"] == "Tattoos")
            .count();
        assert_eq!(tattoos.body["total"], counted);
        assert!(
            tattoos.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|row| row["class"] == "Tattoos")
        );
    }

    // Bad parameters in the API's error shape, an unknown kind.
    let mut bad_client = Client::new(env, "10.8.0.3");
    for bad in [
        "size=0",
        "size=101",
        "page=0",
        "page=x",
        "pictures=2",
        &format!("q={}", "a".repeat(65)),
    ] {
        let answer = bad_client.get(&format!("/api/v1/catalog/peds?{bad}")).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(answer.code(), "bad_parameter", "{bad}");
        assert_eq!(answer.headers["access-control-allow-origin"], "*", "{bad}");
    }
    assert_eq!(
        bad_client.get("/api/v1/catalog/peds?size=100").await.status,
        StatusCode::OK
    );
    let unknown = bad_client.get("/api/v1/catalog/boats").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.code(), "not_found");
    assert_eq!(unknown.headers["access-control-allow-origin"], "*");
    assert_eq!(
        unknown.headers["cross-origin-resource-policy"],
        "cross-origin"
    );
    // Other routes stay closed to other origins.
    let elsewhere = bad_client.get("/api/v1/nothing-here").await;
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
    let mut limited_client = Client::new(env, "10.8.0.4");
    for _ in 0..30 {
        assert_eq!(
            limited_client
                .get("/api/v1/catalog/weapons?q=a")
                .await
                .status,
            StatusCode::OK
        );
    }
    let mut limited = false;
    for _ in 0..80 {
        let answer = limited_client.get("/api/v1/catalog/weapons?q=a").await;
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
