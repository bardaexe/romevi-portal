// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use super::*;

/// What the portal asked Stream: method, path, body.
pub type StreamCalls = Arc<Mutex<Vec<(String, String, Value)>>>;

/// A stand-in for Stream Chat that records every call and agrees to all of them.
pub async fn fake_stream() -> (String, StreamCalls) {
    let calls: StreamCalls = Arc::default();
    let record = calls.clone();
    let app = Router::new().fallback(
        move |method: Method, uri: axum::http::Uri, body: axum::body::Bytes| {
            let record = record.clone();
            async move {
                let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                assert!(
                    uri.query().unwrap_or("").contains("api_key=test-key"),
                    "{uri}"
                );
                let (text, writer) = (
                    body["message"]["text"].clone(),
                    body["message"]["user_id"].clone(),
                );
                record
                    .lock()
                    .unwrap()
                    .push((method.to_string(), uri.path().to_owned(), body));
                let answer = if uri.path().ends_with("/message") {
                    // Stream answers with the message as it keeps it, its writer included.
                    json!({ "message": {
                        "id": "m1", "type": "regular", "text": text,
                        "user": { "id": writer, "name": "Writer" },
                        "created_at": "2026-12-17T09:00:00Z",
                    } })
                } else {
                    json!({})
                };
                axum::Json(answer)
            }
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{address}"), calls)
}

pub fn stream_calls(calls: &StreamCalls, method: &str, path: &str) -> Vec<Value> {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(request_method, request_path, _)| {
            request_method == method && request_path == path
        })
        .map(|(_, _, body)| body.clone())
        .collect()
}
