// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The Stream Chat (getstream.io) client: the server-side calls the portal makes, and the
//! browsers' read-only tokens.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, bail};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use reqwest::Method;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::Sha256;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::platform::config::StreamConfig;

/// Every conversation is a channel of this type.
pub const CHANNEL_TYPE: &str = "romevi";
/// Characters in one message.
pub const MAX_MESSAGE: usize = 2000;
/// How long a browser's token lasts; the page asks for a new one before then.
pub const TOKEN_LIFETIME: Duration = Duration::from_secs(3600);
/// How long one call to Stream may take.
const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
/// The most people remembered as already sent to Stream; past it the list starts again.
const KNOWN_MAX: usize = 100_000;
/// The most characters of Stream's error text kept in our error.
const ERROR_TEXT_KEPT: usize = 500;
/// People sent to Stream in one call (Stream takes at most 100).
const USERS_PER_CALL: usize = 100;

#[derive(Clone)]
pub struct Chat {
    http: reqwest::Client,
    base: String,
    key: String,
    secret: Zeroizing<String>,
    /// People this instance has put in Stream since it started.
    known: Arc<Mutex<HashSet<Uuid>>>,
}

/// A person as Stream shows them in a conversation: their nickname and profile picture.
#[derive(Serialize, Debug)]
pub struct ChatUser {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Always `user`: nobody gets more from a browser.
    pub role: &'static str,
}

impl Chat {
    pub fn new(config: &StreamConfig) -> anyhow::Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder().timeout(HTTP_TIMEOUT).build()?,
            base: config.base_url.clone(),
            key: config.api_key.clone(),
            secret: config.api_secret.clone(),
            known: Arc::default(),
        })
    }

    /// True the first time this instance sees `user`: put them in Stream then.
    pub fn first_time(&self, user: Uuid) -> bool {
        self.known
            .lock()
            .map(|mut known| {
                if known.len() > KNOWN_MAX {
                    known.clear();
                }
                known.insert(user)
            })
            .unwrap_or(true)
    }

    pub fn api_key(&self) -> &str {
        &self.key
    }

    fn jwt(&self, claims: &Value) -> String {
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT"}"#);
        let payload = URL_SAFE_NO_PAD.encode(claims.to_string());
        let signed = format!("{header}.{payload}");
        let mut mac =
            Hmac::<Sha256>::new_from_slice(self.secret.as_bytes()).expect("HMAC takes any key");
        mac.update(signed.as_bytes());
        format!(
            "{signed}.{}",
            URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
        )
    }

    /// A browser's token: it acts as this user and no one else, for [`TOKEN_LIFETIME`].
    pub fn user_token(&self, user: Uuid) -> (String, i64) {
        let now = time::OffsetDateTime::now_utc().unix_timestamp();
        let expires = now + TOKEN_LIFETIME.as_secs() as i64;
        let token = self.jwt(&json!({ "user_id": user.to_string(), "iat": now, "exp": expires }));
        (token, expires)
    }

    async fn call(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> anyhow::Result<Value> {
        let mut url = url::Url::parse(&format!("{}{path}", self.base)).context("Stream URL")?;
        url.query_pairs_mut()
            .append_pair("api_key", &self.key)
            .extend_pairs(query);
        let mut request = self
            .http
            .request(method.clone(), url)
            .header("authorization", self.jwt(&json!({ "server": true })))
            .header("stream-auth-type", "jwt");
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request.send().await.context("Stream is unreachable")?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            bail!(
                "Stream {method} {path}: {status}: {}",
                text.chars().take(ERROR_TEXT_KEPT).collect::<String>()
            );
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    fn channel(id: Uuid) -> String {
        format!("/api/v2/chat/channels/{CHANNEL_TYPE}/{id}")
    }

    /// Makes the channel type and locks it down, and makes sure the app checks tokens and
    /// permissions. Run at start; safe to run again.
    pub async fn setup(&self) -> anyhow::Result<()> {
        self.call(
            Method::PATCH,
            "/api/v2/app",
            &[],
            Some(json!({ "disable_auth_checks": false, "disable_permissions_checks": false })),
        )
        .await?;
        let features = json!({
            "automod": "disabled",
            "automod_behavior": "flag",
            "max_message_length": MAX_MESSAGE,
            "connect_events": true,
            "read_events": true,
            "typing_events": false,
            "custom_events": false,
            "reactions": false,
            "replies": false,
            "quotes": false,
            "uploads": false,
            "url_enrichment": false,
            "search": false,
            "mutes": false,
            "polls": false,
            "reminders": false,
            "push_notifications": false,
            "commands": [],
        });
        let path = format!("/api/v2/chat/channeltypes/{CHANNEL_TYPE}");
        if self.call(Method::GET, &path, &[], None).await.is_err() {
            let mut create = features.clone();
            create["name"] = json!(CHANNEL_TYPE);
            self.call(Method::POST, "/api/v2/chat/channeltypes", &[], Some(create))
                .await?;
        }
        let mut update = features;
        // Each role named here gets exactly this list. A member reads; everything else comes
        // through the portal.
        update["grants"] = json!({
            "user": [],
            "guest": [],
            "anonymous": [],
            "channel_member": ["read-channel", "read-channel-members"],
            "channel_moderator": ["read-channel", "read-channel-members"],
        });
        self.call(Method::PUT, &path, &[], Some(update)).await?;
        Ok(())
    }

    /// Creates or replaces these people as Stream shows them.
    pub async fn upsert_users(&self, users: Vec<ChatUser>) -> anyhow::Result<()> {
        for chunk in users.chunks(USERS_PER_CALL) {
            let map: serde_json::Map<String, Value> = chunk
                .iter()
                .map(|user| {
                    (
                        user.id.clone(),
                        serde_json::to_value(user).unwrap_or(Value::Null),
                    )
                })
                .collect();
            self.call(
                Method::POST,
                "/api/v2/users",
                &[],
                Some(json!({ "users": map })),
            )
            .await?;
        }
        Ok(())
    }

    pub async fn create_channel(
        &self,
        id: Uuid,
        creator: Uuid,
        members: &[Uuid],
        custom: Value,
    ) -> anyhow::Result<()> {
        let members: Vec<Value> = members
            .iter()
            .map(|member| json!({ "user_id": member.to_string() }))
            .collect();
        self.call(
            Method::POST,
            &format!("{}/query", Self::channel(id)),
            &[],
            Some(json!({
                "data": { "created_by_id": creator.to_string(), "members": members, "custom": custom },
                "state": false,
            })),
        )
        .await?;
        Ok(())
    }

    pub async fn add_members(&self, id: Uuid, members: &[Uuid]) -> anyhow::Result<()> {
        let members: Vec<Value> = members
            .iter()
            .map(|member| json!({ "user_id": member.to_string() }))
            .collect();
        self.call(
            Method::POST,
            &Self::channel(id),
            &[],
            Some(json!({ "add_members": members })),
        )
        .await?;
        Ok(())
    }

    pub async fn remove_members(&self, id: Uuid, members: &[Uuid]) -> anyhow::Result<()> {
        let members: Vec<String> = members.iter().map(Uuid::to_string).collect();
        self.call(
            Method::POST,
            &Self::channel(id),
            &[],
            Some(json!({ "remove_members": members })),
        )
        .await?;
        Ok(())
    }

    /// Changes the channel's own fields (a group's `name`, its `owner`).
    pub async fn set_fields(&self, id: Uuid, set: Value) -> anyhow::Result<()> {
        self.call(
            Method::PATCH,
            &Self::channel(id),
            &[],
            Some(json!({ "set": set })),
        )
        .await?;
        Ok(())
    }

    pub async fn delete_channel(&self, id: Uuid) -> anyhow::Result<()> {
        self.call(
            Method::DELETE,
            &Self::channel(id),
            &[("hard_delete", "true")],
            None,
        )
        .await?;
        Ok(())
    }

    /// Sends a message as `user`; answers the message as Stream keeps it.
    pub async fn send_message(&self, id: Uuid, user: Uuid, text: &str) -> anyhow::Result<Value> {
        let answer = self
            .call(
                Method::POST,
                &format!("{}/message", Self::channel(id)),
                &[],
                Some(json!({
                    "message": { "text": text, "user_id": user.to_string() },
                    "skip_enrich_url": true,
                })),
            )
            .await?;
        Ok(answer.get("message").cloned().unwrap_or(Value::Null))
    }

    /// The channels `user` is in, the most recently active first, each with its last
    /// `messages`, its members and `user`'s read state: Stream's own answer, read in `inbox.rs`.
    pub async fn query_channels(
        &self,
        user: Uuid,
        limit: usize,
        messages: usize,
    ) -> anyhow::Result<Value> {
        self.call(
            Method::POST,
            "/api/v2/chat/channels",
            &[],
            Some(json!({
                "filter_conditions": { "type": CHANNEL_TYPE, "members": { "$in": [user.to_string()] } },
                "sort": [{ "field": "last_message_at", "direction": -1 }],
                "limit": limit,
                "message_limit": messages,
                "state": true,
                "watch": false,
                "presence": false,
                "user_id": user.to_string(),
            })),
        )
        .await
    }

    /// One channel as `user` sees it: its latest `messages` (or the latest before the message
    /// `before`), its members and `user`'s read state.
    /// The channel must exist (the portal checked the membership first).
    pub async fn query_channel(
        &self,
        id: Uuid,
        user: Uuid,
        messages: usize,
        before: Option<&str>,
    ) -> anyhow::Result<Value> {
        let mut page = json!({ "limit": messages });
        if let Some(before) = before {
            page["id_lt"] = before.into();
        }
        self.call(
            Method::POST,
            &format!("{}/query", Self::channel(id)),
            &[],
            Some(json!({
                "state": true,
                "watch": false,
                "presence": false,
                "messages": page,
                "user_id": user.to_string(),
            })),
        )
        .await
    }

    pub async fn mark_read(&self, id: Uuid, user: Uuid) -> anyhow::Result<()> {
        self.call(
            Method::POST,
            &format!("{}/read", Self::channel(id)),
            &[],
            Some(json!({ "user_id": user.to_string() })),
        )
        .await?;
        Ok(())
    }

    /// An event only this person's open pages receive.
    pub async fn user_event(&self, user: Uuid, kind: &str, custom: Value) -> anyhow::Result<()> {
        self.call(
            Method::POST,
            &format!("/api/v2/chat/users/{user}/event"),
            &[],
            Some(json!({ "event": { "type": kind, "custom": custom } })),
        )
        .await?;
        Ok(())
    }

    /// Removes people and everything they wrote (an account deleted).
    pub async fn delete_users(&self, users: &[Uuid]) -> anyhow::Result<()> {
        let ids: Vec<String> = users.iter().map(Uuid::to_string).collect();
        self.call(
            Method::POST,
            "/api/v2/users/delete",
            &[],
            Some(json!({ "user_ids": ids, "user": "hard", "messages": "hard", "conversations": "hard" })),
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat() -> Chat {
        Chat::new(&StreamConfig {
            api_key: "key".into(),
            api_secret: Zeroizing::new("secret".into()),
            base_url: "http://localhost".into(),
        })
        .unwrap()
    }

    #[test]
    fn tokens_are_hs256_jwts_for_one_user() {
        let user = Uuid::nil();
        let (token, expires) = chat().user_token(user);
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        assert_eq!(header["alg"], "HS256");
        let claims: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(claims["user_id"], user.to_string());
        assert_eq!(claims["exp"], expires);
        assert!(claims.get("server").is_none());
        // The signature is HMAC-SHA256 of the first two parts under the secret.
        let mut mac = Hmac::<Sha256>::new_from_slice(b"secret").unwrap();
        mac.update(format!("{}.{}", parts[0], parts[1]).as_bytes());
        mac.verify_slice(&URL_SAFE_NO_PAD.decode(parts[2]).unwrap())
            .unwrap();
    }

    #[test]
    fn people_are_plain_users() {
        let user = ChatUser {
            id: "a".into(),
            name: "Ana".into(),
            image: None,
            role: "user",
        };
        assert_eq!(
            serde_json::to_value(&user).unwrap(),
            json!({ "id": "a", "name": "Ana", "role": "user" })
        );
    }
}
