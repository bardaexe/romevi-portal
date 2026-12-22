// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What staff see and decide. The portal checks who they are and their role; the guard service
//! checks the role again and keeps its own record of who looked at what.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{OriginalUri, Path, State};
use axum::http::{Method, StatusCode, Uri};
use axum::routing::{MethodFilter, MethodRouter};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::client::{Headers, configured};
use super::store::{self, Reviewer, TestJoin};
use crate::identity::{Auth, User, audit, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::state::AppState;

/// Where these routes are mounted.
const MOUNTED_AT: &str = "/api/v1/admin/guard";

/// Who may use a route.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Reviewer,
    Admin,
    /// The answer to an appeal: a reviewer may turn it down, all else takes someone out of a ban
    /// from every server and needs an admin.
    AdminUnlessUpheld,
}

/// The answer to an appeal that leaves the ban as it is.
const UPHELD: &str = "upheld";

impl Needs {
    /// Who may send this body.
    fn for_body(self, body: &Value) -> Self {
        match self {
            Self::AdminUnlessUpheld if body["outcome"] == UPHELD => Self::Reviewer,
            Self::AdminUnlessUpheld => Self::Admin,
            needs => needs,
        }
    }
}

/// A route passed on to the service as it is.
pub struct PassedOn {
    pub path: &'static str,
    reads: Option<Needs>,
    /// Its changing method, if it has one.
    writes: Option<(MethodFilter, Needs)>,
}

const fn read(path: &'static str, needs: Needs) -> PassedOn {
    PassedOn {
        path,
        reads: Some(needs),
        writes: None,
    }
}

const fn write(path: &'static str, needs: Needs) -> PassedOn {
    PassedOn {
        path,
        reads: None,
        writes: Some((MethodFilter::POST, needs)),
    }
}

pub const PASSED_ON: &[PassedOn] = &[
    read("/cases", Needs::Reviewer),
    read("/cases/{id}", Needs::Reviewer),
    // A reviewer prepares; only an admin approves a ban from every server.
    write("/cases/{id}/approve", Needs::Admin),
    write("/cases/{id}/reject", Needs::Reviewer),
    write("/cases/{id}/keep", Needs::Admin),
    read("/appeals", Needs::Reviewer),
    write("/appeals/{id}/decide", Needs::AdminUnlessUpheld),
    // What a reviewer would answer, and an admin carrying it out.
    write("/appeals/{id}/prepare", Needs::Reviewer),
    write("/appeals/{id}/confirm", Needs::Admin),
    read("/bans/{id}", Needs::Reviewer),
    write("/bans/{id}/lift", Needs::Admin),
    write("/bans/{id}/split", Needs::Admin),
    write("/bans/{id}/links/{link}/undo", Needs::Admin),
    read("/pending", Needs::Admin),
    PassedOn {
        path: "/waves",
        reads: Some(Needs::Admin),
        writes: Some((MethodFilter::POST, Needs::Admin)),
    },
    write("/waves/switch", Needs::Admin),
    read("/waves/{id}", Needs::Admin),
    write("/waves/{id}/confirm", Needs::Admin),
    write("/waves/{id}/stop", Needs::Admin),
    read("/codes", Needs::Admin),
    PassedOn {
        path: "/codes/{code}",
        reads: None,
        writes: Some((MethodFilter::PUT, Needs::Admin)),
    },
    write("/codes/{code}/withdraw", Needs::Admin),
    read("/lists", Needs::Admin),
    write("/lists/{list}", Needs::Admin),
    write("/lists/{list}/{key}/remove", Needs::Admin),
    read("/stats", Needs::Admin),
    read("/audit", Needs::Admin),
];

/// Which of the anti-cheat's switches are on; [`super::collecting`] changes them.
pub fn collecting() -> MethodRouter<AppState> {
    read("/collecting", Needs::Admin).handler()
}

impl PassedOn {
    pub fn handler(&self) -> MethodRouter<AppState> {
        let mut router = MethodRouter::new();
        if let Some(needs) = self.reads {
            router = router.on(
                MethodFilter::GET,
                move |state: State<AppState>, auth: Auth, uri: OriginalUri| {
                    pass_read(needs, state, auth, uri)
                },
            );
        }
        if let Some((filter, needs)) = self.writes {
            router = router.on(
                filter,
                move |state: State<AppState>,
                      ip: ClientIp,
                      auth: Auth,
                      uri: OriginalUri,
                      method: Method,
                      body: Json<Value>| {
                    pass_write(needs, state, (ip, auth), uri, method, body)
                },
            );
        }
        router
    }
}

/// The headers that name this staff member to the service; 403 when they may not.
pub async fn staff(state: &AppState, user: &User, needs: Needs) -> ApiResult<Headers> {
    let role = if user.has_role(role::ADMIN) {
        "admin"
    } else if needs == Needs::Reviewer && store::is_reviewer(&state.db, user.id).await? {
        "reviewer"
    } else {
        return Err(ApiError::Forbidden("staff only"));
    };
    // Nobody else who may do this: a reviewer is no second person where an admin is needed.
    let people = store::reviewers(&state.db).await?;
    let able = people
        .iter()
        .filter(|person| person.admin || needs == Needs::Reviewer);
    let alone = able.count() <= 1;
    // So the service knows whether anyone but those who approved a ban could answer an appeal.
    let everyone: Vec<String> = people.iter().map(|person| person.id.to_string()).collect();
    Ok(vec![
        ("x-guard-staff", user.id.to_string()),
        ("x-guard-role", role.to_owned()),
        ("x-guard-only-staff", u8::from(alone).to_string()),
        ("x-guard-reviewers", everyone.join(",")),
    ])
}

/// The service's path for a request here. Only plain segments, so no path can climb elsewhere.
fn service_path(uri: &Uri) -> ApiResult<String> {
    let path = uri
        .path()
        .strip_prefix(MOUNTED_AT)
        .ok_or(ApiError::NotFound)?;
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'/';
    if !path.bytes().all(plain) {
        return Err(ApiError::NotFound);
    }
    let query = uri.query().map(|query| format!("?{query}"));
    Ok(format!("/staff{path}{}", query.unwrap_or_default()))
}

async fn pass_read(
    needs: Needs,
    State(state): State<AppState>,
    Auth(user): Auth,
    OriginalUri(uri): OriginalUri,
) -> ApiResult<Json<Value>> {
    let headers = staff(&state, &user, needs).await?;
    let path = service_path(&uri)?;
    let guard = configured(&state)?;
    Ok(Json(guard.send(Method::GET, &path, headers, None).await?))
}

async fn pass_write(
    needs: Needs,
    State(state): State<AppState>,
    (ip, Auth(user)): (ClientIp, Auth),
    OriginalUri(uri): OriginalUri,
    method: Method,
    Json(body): Json<Value>,
) -> ApiResult<Json<Value>> {
    let headers = staff(&state, &user, needs.for_body(&body)).await?;
    let path = service_path(&uri)?;
    let guard = configured(&state)?;
    let answer = guard.send(method, &path, headers, Some(&body)).await?;
    let detail = json!({ "path": path });
    audit(&state, Some(user.id), Some(ip), "guard.staff", detail).await;
    Ok(Json(answer))
}

/// Whether the service is configured and answers, and what it says about itself.
pub async fn status(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Value>> {
    staff(&state, &user, Needs::Reviewer).await?;
    let service = match &state.guard {
        Some(guard) => guard.get("/status").await.ok(),
        None => None,
    };
    Ok(Json(json!({
        "configured": state.guard.is_some(),
        "connected": service.is_some(),
        "service": service,
    })))
}

/// The most accounts and servers asked for in one lookup, each.
const NAMES_MAX: usize = 500;

#[derive(Deserialize)]
pub struct Unnamed {
    #[serde(default)]
    accounts: Vec<Uuid>,
    #[serde(default)]
    servers: Vec<Uuid>,
}

/// The names behind the ids the service works with. Looked up here and only for staff: the service
/// never learns them. A deleted one is left out.
pub async fn names(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(unnamed): Json<Unnamed>,
) -> ApiResult<Json<Value>> {
    staff(&state, &user, Needs::Reviewer).await?;
    if unnamed.accounts.len() > NAMES_MAX || unnamed.servers.len() > NAMES_MAX {
        return Err(ApiError::bad(
            "too_many",
            format!("ask for at most {NAMES_MAX} names at once"),
        ));
    }
    let accounts = store::account_names(&state.db, &unnamed.accounts).await?;
    let servers = store::server_names(&state.db, &unnamed.servers).await?;
    Ok(Json(json!({
        "accounts": accounts.into_iter().collect::<HashMap<_, _>>(),
        "servers": servers.into_iter().collect::<HashMap<_, _>>(),
    })))
}

/// The tickets given for project test servers, newest first.
pub async fn test_joins(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Vec<TestJoin>>> {
    user.require_role(role::ADMIN)?;
    Ok(Json(store::test_joins(&state.db).await?))
}

/// A player's standing as they see it themselves, for support.
pub async fn standing(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    if !user.has_role(role::SUPPORT) && !store::is_reviewer(&state.db, user.id).await? {
        return Err(ApiError::Forbidden("staff only"));
    }
    let path = format!("/accounts/{id}/standing");
    Ok(Json(configured(&state)?.get(&path).await?))
}

/// What the service stores about an account, for an answer to its owner. Each look is recorded, here
/// and in the service.
pub async fn stored(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    let headers = staff(&state, &user, Needs::Admin).await?;
    let path = format!("/staff/accounts/{id}/stored");
    let guard = configured(&state)?;
    let stored = guard.send(Method::GET, &path, headers, None).await?;
    let detail = json!({ "user_id": id });
    audit(&state, Some(user.id), Some(ip), "guard.stored_read", detail).await;
    Ok(Json(stored))
}

pub async fn reviewers(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Vec<Reviewer>>> {
    user.require_role(role::ADMIN)?;
    Ok(Json(store::reviewers(&state.db).await?))
}

#[derive(Deserialize)]
pub struct SetReviewer {
    reviewer: bool,
}

pub async fn set_reviewer(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<SetReviewer>,
) -> ApiResult<StatusCode> {
    user.require_role(role::ADMIN)?;
    if !store::set_reviewer(&state.db, id, body.reviewer).await? {
        return Err(ApiError::NotFound);
    }
    let detail = json!({ "user_id": id, "reviewer": body.reviewer });
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "guard.reviewer_set",
        detail,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reviewer_only_turns_appeals_down() {
        let who = |body: Value| Needs::AdminUnlessUpheld.for_body(&body);
        assert!(who(json!({ "outcome": "upheld" })) == Needs::Reviewer);
        for body in [
            json!({ "outcome": "lifted" }),
            json!({ "outcome": "split" }),
            json!({ "outcome": "account_only" }),
            json!({ "outcome": "Upheld" }),
            json!({}),
            json!(["upheld"]),
        ] {
            assert!(who(body.clone()) == Needs::Admin, "{body}");
        }
    }

    #[test]
    fn only_plain_paths_are_passed_on() {
        let path = |path: &str| service_path(&format!("{MOUNTED_AT}{path}").parse().unwrap());
        assert_eq!(
            path("/cases?state=open").unwrap(),
            "/staff/cases?state=open"
        );
        for climbing in ["/cases/..", "/cases/%2e%2e", "/bans/a%2Fb/lift"] {
            assert!(path(climbing).is_err(), "{climbing}");
        }
    }
}
