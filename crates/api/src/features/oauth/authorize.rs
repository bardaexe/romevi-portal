// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The authorization request: the approval page checks it, the signed-in person answers it.

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};

use super::clients::{CHALLENGE_LEN, Client, STATE_MAX, STATE_MIN, client, loopback, url_safe};
use super::store::{self, NewCode};
use crate::identity::Auth;
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check_address;
use crate::state::AppState;

/// How long a code waits for its exchange.
const CODE_SECONDS: i64 = 300;

/// The authorization request's parameters, as the client put them in the page's address.
#[derive(Deserialize)]
pub struct AuthorizeRequest {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    state: Option<String>,
    scope: Option<String>,
}

/// A request that checked out.
struct Valid {
    client: &'static Client,
    redirect_uri: String,
    challenge: String,
    state: String,
    scope: String,
}

/// Why a request was refused. With no trustworthy client and redirect URI the person is told
/// on the page; otherwise the client is told at its redirect URI (RFC 6749 §4.1.2.1).
enum Refusal {
    Shown(&'static str, &'static str),
    Redirected { redirect: String },
}

type Checked<T> = ApiResult<Result<T, Refusal>>;

/// The client's redirect URI with the answer's parameters, and `iss` (RFC 9207).
fn answer_url(
    state: &AppState,
    redirect_uri: &str,
    params: &[(&str, &str)],
    client_state: Option<&str>,
) -> ApiResult<String> {
    let mut url =
        url::Url::parse(redirect_uri).map_err(|error| ApiError::Internal(error.into()))?;
    {
        let mut query = url.query_pairs_mut();
        for (key, value) in params {
            query.append_pair(key, value);
        }
        if let Some(client_state) = client_state {
            query.append_pair("state", client_state);
        }
        query.append_pair("iss", &state.config.link(""));
    }
    Ok(url.into())
}

/// The client and its loopback address; refused on the page when either is not trustworthy.
fn client_and_redirect(query: &AuthorizeRequest) -> Result<(&'static Client, &str), Refusal> {
    let Some(client) = query.client_id.as_deref().and_then(client) else {
        return Err(Refusal::Shown(
            "invalid_client",
            "This program is not one the portal knows.",
        ));
    };
    let Some(redirect_uri) = query
        .redirect_uri
        .as_deref()
        .filter(|redirect| loopback(redirect))
    else {
        return Err(Refusal::Shown(
            "invalid_redirect_uri",
            "A program can only be signed in on this computer.",
        ));
    };
    Ok((client, redirect_uri))
}

/// The scopes asked for (the client's own when none), sorted and each once; Err when one is not
/// the client's.
fn scopes(client: &Client, asked: Option<&str>) -> Result<String, ()> {
    let mut requested: Vec<&str> = match asked.map(str::trim).filter(|text| !text.is_empty()) {
        Some(scope) => scope.split(' ').filter(|text| !text.is_empty()).collect(),
        None => client.scopes.to_vec(),
    };
    if requested.iter().any(|scope| !client.scopes.contains(scope)) {
        return Err(());
    }
    requested.sort_unstable();
    requested.dedup();
    Ok(requested.join(" "))
}

/// The rest of the request, checked once the client can be told at its own address: the
/// error and its description when something is wrong.
fn check_parameters(
    client: &Client,
    query: &AuthorizeRequest,
    client_state: Option<&str>,
) -> Result<(String, String, String), (&'static str, &'static str)> {
    if query.response_type.as_deref() != Some("code") {
        return Err((
            "unsupported_response_type",
            "only response_type=code is supported",
        ));
    }
    if query.code_challenge_method.as_deref() != Some("S256") {
        return Err((
            "invalid_request",
            "PKCE with code_challenge_method=S256 is required",
        ));
    }
    let challenge = query
        .code_challenge
        .as_deref()
        .filter(|challenge| url_safe(challenge, CHALLENGE_LEN, CHALLENGE_LEN, &[]));
    let Some(challenge) = challenge else {
        return Err((
            "invalid_request",
            "code_challenge must be a base64url SHA-256 (43 characters)",
        ));
    };
    let Some(client_state) = client_state.filter(|client_state| client_state.len() >= STATE_MIN)
    else {
        return Err((
            "invalid_request",
            "state is required: at least 16 random characters",
        ));
    };
    let scope = scopes(client, query.scope.as_deref()).map_err(|()| {
        (
            "invalid_scope",
            "a requested scope is not available to this client",
        )
    })?;
    Ok((challenge.to_owned(), client_state.to_owned(), scope))
}

fn validate(state: &AppState, query: &AuthorizeRequest) -> Checked<Valid> {
    let (client, redirect_uri) = match client_and_redirect(query) {
        Ok(found) => found,
        Err(refusal) => return Ok(Err(refusal)),
    };
    // From here on the client is told at its own address.
    let client_state = query
        .state
        .as_deref()
        .filter(|client_state| url_safe(client_state, 1, STATE_MAX, b".~"));
    match check_parameters(client, query, client_state) {
        Ok((challenge, state, scope)) => Ok(Ok(Valid {
            client,
            redirect_uri: redirect_uri.to_owned(),
            challenge,
            state,
            scope,
        })),
        Err((error, description)) => Ok(Err(Refusal::Redirected {
            redirect: answer_url(
                state,
                redirect_uri,
                &[("error", error), ("error_description", description)],
                client_state,
            )?,
        })),
    }
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Page {
    /// Show the approval page.
    Ask {
        client_id: &'static str,
        client_name: &'static str,
        scope: Vec<String>,
    },
    /// Refused: tell the person, with no link back to the program.
    Refused {
        error: &'static str,
        message: &'static str,
    },
    /// Refused: send the browser back to the program, which shows why.
    Redirect { redirect: String },
}

/// What the approval page shows for a request. Needs no sign-in: it only reads the request.
pub async fn check_request(
    State(state): State<AppState>,
    Query(query): Query<AuthorizeRequest>,
) -> ApiResult<Json<Page>> {
    Ok(Json(match validate(&state, &query)? {
        Ok(valid) => Page::Ask {
            client_id: valid.client.id,
            client_name: valid.client.name,
            scope: valid.scope.split(' ').map(str::to_owned).collect(),
        },
        Err(Refusal::Shown(error, message)) => Page::Refused { error, message },
        Err(Refusal::Redirected { redirect }) => Page::Redirect { redirect },
    }))
}

#[derive(Deserialize)]
pub struct Answer {
    #[serde(flatten)]
    request: AuthorizeRequest,
    approve: bool,
}

#[derive(Serialize)]
pub struct Answered {
    /// Where the page sends the browser: the client's redirect URI with the answer.
    redirect: String,
}

/// The signed-in person's answer. Approving issues a one-time code for the client.
pub async fn answer(
    State(state): State<AppState>,
    Auth(user): Auth,
    ip: ClientIp,
    Json(body): Json<Answer>,
) -> ApiResult<Json<Answered>> {
    check_address(&state.limits.oauth, ip.0)?;
    let valid = match validate(&state, &body.request)? {
        Ok(valid) => valid,
        Err(Refusal::Shown(error, message)) => return Err(ApiError::bad(error, message)),
        Err(Refusal::Redirected { redirect }) => return Ok(Json(Answered { redirect })),
    };
    let code = match body.approve {
        true => Some(issue_code(&state, &valid, user.id).await?),
        false => None,
    };
    let params = match &code {
        Some(code) => vec![("code", code.as_str())],
        None => vec![
            ("error", "access_denied"),
            ("error_description", "the person declined"),
        ],
    };
    let redirect = answer_url(&state, &valid.redirect_uri, &params, Some(&valid.state))?;
    Ok(Json(Answered { redirect }))
}

/// A one-time code for an approved request.
async fn issue_code(state: &AppState, valid: &Valid, user: uuid::Uuid) -> ApiResult<String> {
    let (code, hash) = crypto::token("");
    let new = NewCode {
        hash: &hash,
        client_id: valid.client.id,
        user_id: user,
        challenge: &valid.challenge,
        redirect_uri: &valid.redirect_uri,
        scope: &valid.scope,
        seconds: CODE_SECONDS,
    };
    store::insert_code(&state.db, new).await?;
    Ok(code)
}
