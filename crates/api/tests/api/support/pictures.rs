// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use super::*;

pub async fn upload_avatar(client: &mut Client<'_>, file: &[u8]) -> Answer {
    let boundary = "romeviboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"me.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = client
        .request(Method::POST, "/api/v1/account/avatar")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    client.send(request).await
}

/// The raw answer to a GET with no session: (status, content type, body).
/// The response's `cross-origin-resource-policy`: who may embed it.
pub async fn resource_policy(env: &Env, path: &str) -> String {
    let request = Request::builder()
        .uri(path)
        .header("x-real-ip", "10.0.9.9")
        .body(Body::empty())
        .unwrap();
    let response = env.app.clone().oneshot(request).await.unwrap();
    response
        .headers()
        .get("cross-origin-resource-policy")
        .map(|header| header.to_str().unwrap().to_owned())
        .unwrap_or_default()
}

pub async fn fetch(env: &Env, path: &str) -> (StatusCode, String, Vec<u8>) {
    let request = Request::builder()
        .uri(path)
        .header("x-real-ip", "10.0.9.9")
        .body(Body::empty())
        .unwrap();
    let response = env.app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let kind = response
        .headers()
        .get("content-type")
        .map(|header| header.to_str().unwrap().to_owned())
        .unwrap_or_default();
    (
        status,
        kind,
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
}

pub fn jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(width, height)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    bytes
}
