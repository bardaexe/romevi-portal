// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! May this player join this server? Bans first, then the rule of project test servers.
//!
//! A project test server is one whose license was made as such by a developer. Only accounts with
//! the developer role get a ticket for it, while its owner has the role too, and that ticket says
//! `project_test`: the one thing that lets a game server take a game without checks. So the claim
//! is given only when it can't be used elsewhere: the ticket names the server's key and its
//! portal id, and no other running server shows the same key.

use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use super::client::{Failure, configured, unavailable};
use super::store::{self, Server};
use crate::identity::{User, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::state::AppState;

pub struct JoinRequest<'a> {
    /// The ticket's `jti`.
    pub ticket: &'a str,
    pub user: &'a User,
    pub ip: ClientIp,
    pub server: Option<Uuid>,
    pub session: Option<Uuid>,
}

/// What a granted join puts into the ticket.
#[derive(Default)]
pub struct Admission {
    level: Option<String>,
    platform: Option<String>,
    session: Option<String>,
    /// Until when an unproven PC is let in all the same, in Unix seconds.
    pass_until: Option<i64>,
    /// The project test server the ticket is for.
    test_server: Option<Uuid>,
}

impl Admission {
    /// The integrity level, or `none` without the service.
    pub fn level(&self) -> &str {
        self.level.as_deref().unwrap_or("none")
    }

    pub fn pass_until(&self) -> Option<i64> {
        self.pass_until
    }

    pub fn project_test(&self) -> bool {
        self.test_server.is_some()
    }

    /// Adds `guard`, `platform` and `gsid` when the service answered, `guard_pass` for a PC with a
    /// pass, and `project_test` with
    /// `server` for a project test server only. Without either, the ticket is as it always was.
    pub fn add_claims(&self, claims: &mut Value) {
        for (name, value) in [
            ("guard", &self.level),
            ("platform", &self.platform),
            ("gsid", &self.session),
        ] {
            if let Some(value) = value {
                claims[name] = json!(value);
            }
        }
        if let Some(until) = self.pass_until {
            claims["guard_pass"] = json!(until);
        }
        if let Some(server) = self.test_server {
            claims["project_test"] = json!(true);
            claims["server"] = json!(server);
        }
    }
}

/// `403 banned` or `403 banned_here`, with the notice the player sees and where to appeal.
fn banned(state: &AppState, here: bool, mut notice: Value) -> ApiError {
    let (code, message) = if here {
        ("banned_here", "you are banned from this server")
    } else {
        let page = notice["number"]
            .as_i64()
            .map_or("/bans".into(), |number| format!("/bans?case={number}"));
        notice["appeal_url"] = json!(state.config.link(&page));
        ("banned", "you are banned from ROME VI")
    };
    ApiError::Passed(
        StatusCode::FORBIDDEN,
        code.into(),
        message.into(),
        Some(notice),
    )
}

/// The refusal in a service's answer, if it is one. An answer that can't be read refuses too.
pub fn refusal(state: &AppState, answer: &Value) -> Option<ApiError> {
    match answer["verdict"].as_str() {
        Some("clear") => None,
        Some("banned_here") => Some(banned(state, true, answer["notice"].clone())),
        Some("banned") => Some(banned(state, false, answer["notice"].clone())),
        _ => Some(unavailable()),
    }
}

/// Whether the project test rule lets this player in, or what refuses them.
fn test_rule(user: &User, server: &Server) -> ApiResult<()> {
    if !user.has_role(role::DEVELOPER) || !server.owner_is_developer {
        return Err(ApiError::refused(
            "developers_only",
            "this is a test server for ROME VI's developers",
        ));
    }
    if !server.key_is_its_own {
        return Err(ApiError::conflict(
            "server_not_running",
            "this test server is not running",
        ));
    }
    Ok(())
}

pub async fn admit(state: &AppState, request: JoinRequest<'_>) -> ApiResult<Admission> {
    let server = match request.server {
        Some(id) => store::server(&state.db, id).await?,
        None => None,
    };
    let test_server = server.as_ref().filter(|server| server.project_test);
    let tested = test_server.map_or(Ok(()), |server| test_rule(request.user, server));
    let mut admission = Admission::default();
    if state.guard.is_some() {
        let answer = ask(state, &request, server.as_ref(), tested.is_ok()).await?;
        let text = |field: &str| answer[field].as_str().map(str::to_owned);
        admission.level = text("level");
        admission.platform = text("platform");
        admission.session = text("session");
        admission.pass_until = answer["pass_until"].as_i64();
    }
    tested?;
    if let Some(server) = test_server {
        let detail = json!({
            "server_id": server.id,
            "level": admission.level.as_deref().unwrap_or("no guard"),
            "guard_session": admission.session,
            "ticket": request.ticket,
        });
        store::record_test_join(&state.db, request.user.id, request.ip, detail).await?;
        admission.test_server = Some(server.id);
    }
    Ok(admission)
}

/// The service's answer to a join; null when it is down and the server does without it. `issue`: a
/// ticket follows unless the player is banned.
async fn ask(
    state: &AppState,
    request: &JoinRequest<'_>,
    server: Option<&Server>,
    issue: bool,
) -> ApiResult<Value> {
    let body = json!({
        "ticket": request.ticket,
        "account": request.user.id,
        "server": server.map(|server| server.id),
        "owner": server.map(|server| server.owner_id),
        "session": request.session,
        "project_test": server.is_some_and(|server| server.project_test),
        "asks": server.is_some_and(|server| server.asks_for_guard),
        "issue": issue,
    });
    match configured(state)?.post("/joins", &body).await {
        Ok(answer) => refusal(state, &answer).map_or(Ok(answer), Err),
        Err(Failure::Unavailable) => {
            // Bans followed earlier still hold.
            if let Some(notice) = store::standing(&state.db, request.user.id).await? {
                return Err(banned(state, false, json!(notice)));
            }
            if server.is_some_and(|server| server.asks_for_guard) {
                return Err(unavailable());
            }
            Ok(Value::Null)
        }
        Err(refused) => Err(refused.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_service_the_ticket_gains_nothing() {
        let mut claims = json!({ "sub": "a" });
        let admission = Admission::default();
        admission.add_claims(&mut claims);
        assert_eq!(claims, json!({ "sub": "a" }));
        assert_eq!(admission.level(), "none");
        assert!(!admission.project_test());
    }
}
