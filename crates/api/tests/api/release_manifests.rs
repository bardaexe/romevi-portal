// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A release's signed manifest: signed with the key of the configuration, read back with the
//! published one, and never in the way of a release.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, VerifyingKey};
use rand::RngCore;
use romevi_portal_api::platform::release_key::ReleaseKey;
use sha2::{Digest, Sha256};

use crate::assets::zip_of;
use crate::support::*;

/// The release tooling's bearer token in the tests' configuration.
const RELEASE_TOKEN: &str = "Bearer release-token-for-tests";

/// A key made for this run only.
pub fn throwaway_release_key() -> ReleaseKey {
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    ReleaseKey::from_hex(&hex::encode(seed)).unwrap()
}

/// Puts `bytes` in storage and registers them; the release's id.
async fn publish(env: &Env, kind: (&str, &str, &str), file: &str, bytes: Vec<u8>) -> String {
    let (product, channel, version) = kind;
    let key = format!("releases/{product}/{channel}/windows/{version}/{file}");
    let size = bytes.len();
    env.state.storage.put(&key, bytes).await.unwrap();
    let mut tool = Client::new(env, "10.0.8.1");
    tool.auth = Some(RELEASE_TOKEN.into());
    let reply = tool
        .post(
            "/api/v1/releases",
            json!({ "product": product, "channel": channel, "platform": "windows", "version": version,
                "file_name": file, "storage_key": key, "size": size, "sha256": "CD".repeat(32) }),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

/// The payload of a manifest whose signature checks against the published key.
fn opened(manifest: &str, keys: &Value) -> Value {
    let (input, signature) = manifest.rsplit_once('.').unwrap();
    let (header, payload) = input.split_once('.').unwrap();
    let read = |part: &str| URL_SAFE_NO_PAD.decode(part).unwrap();
    let header: Value = serde_json::from_slice(&read(header)).unwrap();
    assert_eq!(header["alg"], "EdDSA");
    assert_eq!(header["typ"], "romevi-release-manifest+jws");
    assert_eq!(header["kid"], keys["keys"][0]["kid"]);
    let public: [u8; 32] = read(keys["keys"][0]["x"].as_str().unwrap())
        .try_into()
        .unwrap();
    VerifyingKey::from_bytes(&public)
        .unwrap()
        .verify_strict(
            input.as_bytes(),
            &Signature::from_slice(&read(signature)).unwrap(),
        )
        .unwrap();
    serde_json::from_slice(&read(payload)).unwrap()
}

async fn manifest_of(client: &mut Client<'_>, id: &str) -> Answer {
    client
        .get(&format!("/api/v1/downloads/{id}/manifest"))
        .await
}

pub async fn release_manifests(env: &Env) {
    let mut anyone = Client::new(env, "10.0.8.2");
    let keys = anyone.get("/api/v1/downloads/keys").await;
    assert_eq!(keys.status, StatusCode::OK);

    // A package that lists its files: every one is in the manifest.
    let hash = "ab".repeat(32);
    let list = format!("{hash}  ./bin/launch.ps1\n{hash}  ./framework/a.dll\n");
    let package = zip_of(&[("SHA256SUMS", list.as_str()), ("bin/launch.ps1", "x")]);
    let size = package.len();
    let id = publish(env, ("client", "release", "0.1.1"), "client.zip", package).await;
    let reply = manifest_of(&mut anyone, &id).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let signed = opened(reply.body["manifest"].as_str().unwrap(), &keys.body);
    assert_eq!(
        signed,
        json!({ "format": 1, "product": "client", "channel": "release", "platform": "windows", "version": "0.1.1",
            "package": { "name": "client.zip", "size": size, "sha256": "cd".repeat(32) },
            "files": [{ "path": "bin/launch.ps1", "sha256": hash }, { "path": "framework/a.dll", "sha256": hash }] })
    );

    // A single program is its own list.
    let id = publish(
        env,
        ("launcher", "release", "2.6.0"),
        "romevi.exe",
        b"program".to_vec(),
    )
    .await;
    let reply = manifest_of(&mut anyone, &id).await;
    let signed = opened(reply.body["manifest"].as_str().unwrap(), &keys.body);
    assert_eq!(
        signed["files"],
        json!([{ "path": "romevi.exe", "sha256": "cd".repeat(32) }])
    );

    // A package without a list, one whose list does not read, and a file that is no ZIP: each is
    // published as before, and its manifest names the package only.
    for (version, bytes) in [
        ("1", zip_of(&[("server.txt", "x")])),
        ("2", zip_of(&[("SHA256SUMS", "not a list")])),
        ("3", b"not a zip".to_vec()),
        ("4", Vec::new()),
    ] {
        let id = publish(env, ("server", "release", version), "server.zip", bytes).await;
        let reply = manifest_of(&mut anyone, &id).await;
        let signed = opened(reply.body["manifest"].as_str().unwrap(), &keys.body);
        assert_eq!(signed["files"], Value::Null, "version {version}");
        assert_eq!(signed["package"]["sha256"], "cd".repeat(32));
    }

    mod_releases(env, &keys.body).await;

    // Dev's manifests are for those who see Dev.
    let id = publish(
        env,
        ("client", "dev", "0.1.2"),
        "client.zip",
        zip_of(&[("a", "x")]),
    )
    .await;
    assert_eq!(
        manifest_of(&mut anyone, &id).await.status,
        StatusCode::NOT_FOUND
    );
}

/// Registers a package of ROME VI as a mod.
async fn publish_mod(env: &Env, version: &str, bytes: Vec<u8>) -> Answer {
    const FILE: &str = "romevi-mod-windows.zip";
    let key = format!("releases/mod/release/windows/{version}/{FILE}");
    let size = bytes.len();
    env.state.storage.put(&key, bytes).await.unwrap();
    let mut tool = Client::new(env, "10.0.8.4");
    tool.auth = Some(RELEASE_TOKEN.into());
    tool.post(
        "/api/v1/releases",
        json!({ "product": "mod", "channel": "release", "platform": "windows", "version": version,
            "file_name": FILE, "storage_key": key, "size": size, "sha256": "CD".repeat(32) }),
    )
    .await
}

/// The mod is listed for everyone like the other downloads, and only with its files in its manifest.
async fn mod_releases(env: &Env, keys: &Value) {
    for (version, bytes) in [
        ("0.2.0", zip_of(&[("framework/romevi-client.dll", "x")])),
        ("0.2.1", zip_of(&[("SHA256SUMS", "not a list")])),
        ("0.2.2", b"not a zip".to_vec()),
    ] {
        let reply = publish_mod(env, version, bytes).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{version}");
        assert_eq!(
            reply.body["error"]["code"], "unlisted_files",
            "{}",
            reply.body
        );
    }
    let hash = "ab".repeat(32);
    let list = format!("{hash}  framework/romevi-client.dll\n");
    let package = zip_of(&[("SHA256SUMS", list.as_str())]);
    let reply = publish_mod(env, "0.2.3", package).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let id = reply.body["id"].as_str().unwrap().to_owned();
    let mut anyone = Client::new(env, "10.0.8.5");
    let listed = anyone.get("/api/v1/downloads").await;
    let mods: Vec<&Value> = (listed.body.as_array().unwrap().iter())
        .filter(|release| release["product"] == "mod")
        .collect();
    assert_eq!(mods.len(), 1, "a refused one is not registered");
    assert_eq!(
        (&mods[0]["id"], &mods[0]["version"]),
        (&json!(id), &json!("0.2.3"))
    );
    let signed = manifest_of(&mut anyone, &id).await;
    let signed = opened(signed.body["manifest"].as_str().unwrap(), keys);
    assert_eq!(signed["product"], "mod");
    assert_eq!(signed["files"][0]["path"], "framework/romevi-client.dll");
    // A package without the first DLL, then one whose list says something else of it.
    // JSON, so that the test's client reads it back.
    const DLL: &str = "\"the DLL\"";
    let first = "/api/v1/downloads/romevi.dll";
    assert_eq!(anyone.get(first).await.status, StatusCode::NOT_FOUND);
    let of = |sha256: &str| {
        let list = format!("{hash}  framework/romevi-client.dll\n{sha256}  mods/romevi.dll\n");
        zip_of(&[("SHA256SUMS", list.as_str()), ("mods/romevi.dll", DLL)])
    };
    publish_mod(env, "0.2.5", of(&hash)).await;
    let refused = anyone.get(first).await;
    assert_eq!(refused.status, StatusCode::INTERNAL_SERVER_ERROR);
    let right = hex::encode(Sha256::digest(DLL));
    let id = publish_mod(env, "0.2.6", of(&right)).await.body["id"].clone();
    let given = anyone.get(first).await;
    assert_eq!(given.status, StatusCode::OK);
    assert_eq!(given.body, "the DLL");
    let kept = &given.headers["content-disposition"];
    assert_eq!(kept, "attachment; filename=\"romevi.dll\"");
    // What the DLL in a game reads: the newest one's manifest, and where its package is.
    let feed = anyone.get("/api/v1/downloads/mod").await;
    assert_eq!(feed.status, StatusCode::OK, "{}", feed.body);
    let signed = opened(feed.body["manifest"].as_str().unwrap(), keys);
    assert_eq!(signed["version"], "0.2.6");
    let link = format!("/api/v1/downloads/{}/file", id.as_str().unwrap());
    assert_eq!(feed.body["url"], link);
    assert_eq!(anyone.get(&link).await.status, StatusCode::OK);
}

/// Without a release key everything else works, and a release has no manifest.
pub async fn release_manifests_unsigned(env: &Env) {
    let list = format!("{}  a.dll\n", "ab".repeat(32));
    let reply = publish_mod(env, "0.2.4", zip_of(&[("SHA256SUMS", list.as_str())])).await;
    assert_eq!(
        reply.status,
        StatusCode::SERVICE_UNAVAILABLE,
        "{}",
        reply.body
    );
    let mut anyone = Client::new(env, "10.0.8.3");
    for path in ["mod", "romevi.dll"] {
        let none = anyone.get(&format!("/api/v1/downloads/{path}")).await;
        assert_eq!(none.status, StatusCode::NOT_FOUND, "{path}");
    }
    let id = publish(
        env,
        ("launcher", "release", "2.6.0"),
        "romevi.exe",
        b"program".to_vec(),
    )
    .await;
    let reply = anyone
        .get(&format!("/api/v1/downloads/{id}/manifest"))
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body, json!({ "manifest": null }));
    let keys = anyone.get("/api/v1/downloads/keys").await;
    assert_eq!(keys.body, json!({ "keys": [] }));
    let link = anyone.get(&format!("/api/v1/downloads/{id}")).await;
    assert_eq!(link.status, StatusCode::OK, "{}", link.body);
}
