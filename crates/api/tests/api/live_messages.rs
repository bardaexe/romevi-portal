// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use std::time::Duration;

use axum::body::BodyDataStream;
use futures::StreamExt;

use crate::support::*;

const EVENTS: &str = "/api/v1/launcher/chat/events";
/// Longer than any answer takes: a test that waits this long has failed.
const NEVER: Duration = Duration::from_secs(30);

/// An answer that stays open, read one piece of news at a time.
struct Open {
    status: StatusCode,
    body: BodyDataStream,
    read: String,
}

impl Open {
    async fn at(env: &Env, launcher: &Client<'_>, after: &str) -> Self {
        let request = Request::builder()
            .uri(format!("{EVENTS}{after}"))
            .header("x-real-ip", &launcher.ip)
            .header("authorization", launcher.auth.clone().unwrap_or_default())
            .body(Body::empty())
            .unwrap();
        let answer = env.app.clone().oneshot(request).await.unwrap();
        Self {
            status: answer.status(),
            body: answer.into_body().into_data_stream(),
            read: String::new(),
        }
    }

    /// The next news; none when the answer ended.
    async fn news(&mut self) -> Option<Value> {
        loop {
            if let Some((event, rest)) = self.read.split_once("\n\n") {
                let data = event.strip_prefix("data: ").map(str::to_owned);
                self.read = rest.to_owned();
                match data {
                    Some(data) => return Some(serde_json::from_str(&data).unwrap()),
                    // A line that only says it is still there.
                    None => continue,
                }
            }
            let piece = tokio::time::timeout(NEVER, self.body.next())
                .await
                .expect("news in time")?;
            self.read
                .push_str(std::str::from_utf8(&piece.unwrap()).unwrap());
        }
    }
}

/// What happens in conversations reaches the launchers of the people in them, as it happens, and
/// nobody else's; the answers are limited per person and end when the API closes.
pub async fn live_messages(env: &Env) {
    let mut ana = verified(env, "10.0.14.1", "liveana", "liveana@example.com").await;
    let mut ben = verified(env, "10.0.14.2", "liveben", "liveben@example.com").await;
    let mut cat = verified(env, "10.0.14.3", "livecat", "livecat@example.com").await;
    befriend(&mut ana, &mut ben, "liveben").await;
    let (ana_id, ben_id) = (id_of(&mut ana).await, id_of(&mut ben).await);
    let mut launchers = Vec::new();
    for (client, ip) in [
        (&mut ana, "10.0.14.4"),
        (&mut ben, "10.0.14.5"),
        (&mut cat, "10.0.14.6"),
    ] {
        let (access, _) = launcher_tokens(env, client, ip).await;
        let mut launcher = Client::new(env, ip);
        launcher.auth = Some(format!("Bearer {access}"));
        launchers.push(launcher);
    }
    env.state.notices.ready().await;

    let stranger = Client::new(env, "10.0.14.9");
    let refused = Open::at(env, &stranger, "").await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    let inbox = launchers[1]
        .get("/api/v1/launcher/chat/conversations")
        .await;
    assert!(
        inbox.body["events_url"].as_str().unwrap().ends_with(EVENTS),
        "{}",
        inbox.body
    );

    let mut bens = Open::at(env, &launchers[1], "").await;
    let mut cats = Open::at(env, &launchers[2], "").await;
    assert_eq!(bens.status, StatusCode::OK);
    let start = bens.news().await.unwrap();
    assert_eq!(
        (&start["events"], &start["missed"]),
        (&json!([]), &json!(false))
    );
    cats.news().await.unwrap();

    // A conversation begins, and something is said in it.
    let direct = launchers[0]
        .post(
            "/api/v1/launcher/chat/direct",
            json!({ "user": ben_id.clone() }),
        )
        .await;
    let direct = direct.body["id"].clone();
    let begun = bens.news().await.unwrap();
    assert_eq!(
        begun["events"],
        json!([{ "type": "notification.added_to_channel", "channel_id": direct }])
    );
    let messages = format!(
        "/api/v1/launcher/chat/conversations/{}/messages",
        direct.as_str().unwrap()
    );
    launchers[0]
        .post(&messages, json!({ "text": "are you there?" }))
        .await;
    let said = bens.news().await.unwrap();
    assert_eq!(said["events"][0]["type"], "message.new");
    assert_eq!(said["events"][0]["message"]["text"], "are you there?");
    assert_eq!(said["events"][0]["message"]["user"]["id"], json!(ana_id));

    // The answer ends; the next one goes on after the first event, with the one that came since.
    drop(bens);
    let place = format!("?after={}", begun["after"].as_str().unwrap());
    let mut bens = Open::at(env, &launchers[1], &place).await;
    let since = bens.news().await.unwrap();
    assert_eq!(since["missed"], json!(false));
    assert_eq!(since["events"].as_array().unwrap().len(), 1);
    assert_eq!(since["events"][0]["message"]["text"], "are you there?");
    let mut nowhere = Open::at(env, &launchers[1], "?after=x").await;
    assert_eq!(nowhere.news().await.unwrap()["missed"], json!(true));

    // Two more are taken, a fifth is not; one that ended gives its place back.
    let mut more = Vec::new();
    for _ in 0..2 {
        let mut open = Open::at(env, &launchers[1], "").await;
        open.news().await.unwrap();
        more.push(open);
    }
    let fifth = Open::at(env, &launchers[1], "").await;
    assert_eq!(fifth.status, StatusCode::TOO_MANY_REQUESTS);
    more.pop();
    let again = Open::at(env, &launchers[1], "").await;
    assert_eq!(again.status, StatusCode::OK);

    // The API closes: every answer ends, or it would wait for them. Cat heard of nothing.
    env.state.closing.send_replace(true);
    assert_eq!(cats.news().await, None);
    assert_eq!(bens.news().await, None);
    env.state.closing.send_replace(false);
}
