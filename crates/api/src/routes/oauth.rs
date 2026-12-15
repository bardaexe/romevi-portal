// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The portal's own OAuth 2.0 authorization server. Other ROME VI programs (the launcher first)
//! sign in to an account through it; the portal itself signs in with nothing but passwords.
//!
//! Standards followed:
//! - RFC 6749: the authorization code grant, refresh tokens, and the error responses.
//! - RFC 7636: PKCE, required, S256 only.
//! - RFC 8252: native apps; a public client (no secret) receiving the code on a loopback address
//!   on any port it chose (`http://127.0.0.1:<port>/callback`).
//! - RFC 7009: revocation. RFC 8414: server metadata. RFC 9207: `iss` on the authorization
//!   response, so a client can tell the answer came from this server.
//! - OAuth 2.0 Security BCP (RFC 9700): refresh tokens rotate on every use, and a used one
//!   presented again ends the grant (it was copied).
//!
//! The flow:
//! 1. The client opens `/oauth/authorize?response_type=code&client_id=…&redirect_uri=…&
//!    code_challenge=…&code_challenge_method=S256&state=…&scope=…` in the browser. That page
//!    (the web app) checks the request with `GET /api/v1/oauth/authorize`, has the person sign
//!    in, and sends their answer with `POST /api/v1/oauth/authorize`.
//! 2. The browser goes to the client's `redirect_uri` with `code`, `state` and `iss`, or with
//!    `error=access_denied`.
//! 3. The client calls `POST /api/v1/oauth/token` (form-encoded) with the code and its verifier,
//!    and gets a one-hour access token and a refresh token.
//!
//! Access tokens are accepted only by the endpoints of the scopes granted (`launcher`: see
//! `routes::launcher`, and the Downloads' reads in `routes::downloads`), never by the rest of
//! the browser API: a stolen token cannot change a password, an email or delete an account.

use axum::extract::{Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::json;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits::check;
use crate::session::{self, Auth, USER_COLUMNS, User};
use crate::state::AppState;

/// Access tokens start with this, refresh tokens with [`REFRESH_PREFIX`], so a leaked one is
/// recognisable (and scannable).
pub const ACCESS_PREFIX: &str = "romevi_at_";
pub const REFRESH_PREFIX: &str = "romevi_rt_";
pub const ACCESS_SECONDS: i64 = 3600;
/// A grant lapses after this long without its refresh token being used.
pub const GRANT_IDLE_DAYS: i64 = 90;
const CODE_SECONDS: i64 = 300;
/// The most grants one account keeps per client (one per signed-in device); the oldest goes.
const MAX_GRANTS: i64 = 20;

/// What a client may ask for. `launcher`: who the person is, their benchmark sessions, and later
/// joining servers as them.
pub const SCOPE_LAUNCHER: &str = "launcher";

/// A registered client. All are public clients (RFC 6749 §2.1): programs on people's computers
/// cannot keep a secret, so PKCE is what binds a code to the program that asked for it.
pub struct Client {
    pub id: &'static str,
    /// Shown on the approval page.
    pub name: &'static str,
    pub scopes: &'static [&'static str],
}

pub const CLIENTS: &[Client] = &[Client {
    id: "romevi-launcher",
    name: "ROME VI launcher",
    scopes: &[SCOPE_LAUNCHER],
}];

fn client(id: &str) -> Option<&'static Client> {
    CLIENTS.iter().find(|c| c.id == id)
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/authorize", get(check_request).post(answer))
        .route("/token", post(token))
        .route("/revoke", post(revoke))
        .route("/metadata", get(metadata))
        .route("/jwks", get(jwks))
}

/// The keys server join tickets are signed with (RFC 7517; see `crate::signing`).
async fn jwks(State(state): State<AppState>) -> Response {
    let mut response = Json(state.signer.jwks()).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    response
}

/// RFC 8414 server metadata, also served at `/.well-known/oauth-authorization-server`.
pub async fn metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    let c = &state.config;
    Json(json!({
        "issuer": c.link(""),
        "authorization_endpoint": c.link("/oauth/authorize"),
        "token_endpoint": c.link("/api/v1/oauth/token"),
        "revocation_endpoint": c.link("/api/v1/oauth/revoke"),
        "jwks_uri": c.link("/api/v1/oauth/jwks"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": [SCOPE_LAUNCHER],
        "authorization_response_iss_parameter_supported": true,
    }))
}

// ---- The authorization request -------------------------------------------------------------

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

/// The loopback address a code may be sent to (RFC 8252 §7.3): `http://127.0.0.1:<port>/callback`
/// or the IPv6 form, on a port a program may open without privileges. Not `localhost`, which a
/// hosts file can point elsewhere.
pub fn loopback(redirect: &str) -> bool {
    let Ok(url) = url::Url::parse(redirect) else {
        return false;
    };
    let host_ok = matches!(url.host_str(), Some("127.0.0.1") | Some("[::1]"));
    redirect.len() <= 255
        && url.scheme() == "http"
        && host_ok
        && url.port().is_some_and(|p| p >= 1024)
        && url.path() == "/callback"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn url_safe(text: &str, min: usize, max: usize, extra: &[u8]) -> bool {
    (min..=max).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || extra.contains(&b))
}

/// The client's redirect URI with the answer's parameters, and `iss` (RFC 9207).
fn answer_url(
    state: &AppState,
    redirect_uri: &str,
    params: &[(&str, &str)],
    client_state: Option<&str>,
) -> ApiResult<String> {
    let mut url = url::Url::parse(redirect_uri).map_err(|e| ApiError::Internal(e.into()))?;
    {
        let mut q = url.query_pairs_mut();
        for (k, v) in params {
            q.append_pair(k, v);
        }
        if let Some(s) = client_state {
            q.append_pair("state", s);
        }
        q.append_pair("iss", &state.config.link(""));
    }
    Ok(url.into())
}

fn validate(state: &AppState, q: &AuthorizeRequest) -> ApiResult<Result<Valid, Refusal>> {
    let Some(client) = q.client_id.as_deref().and_then(client) else {
        return Ok(Err(Refusal::Shown(
            "invalid_client",
            "This program is not one the portal knows.",
        )));
    };
    let Some(redirect_uri) = q.redirect_uri.as_deref().filter(|r| loopback(r)) else {
        return Ok(Err(Refusal::Shown(
            "invalid_redirect_uri",
            "A program can only be signed in on this computer.",
        )));
    };
    // From here on the client is told at its own address.
    let client_state = q.state.as_deref().filter(|s| url_safe(s, 1, 128, b".~"));
    let redirect = |error: &str, description: &str| -> ApiResult<Result<Valid, Refusal>> {
        Ok(Err(Refusal::Redirected {
            redirect: answer_url(
                state,
                redirect_uri,
                &[("error", error), ("error_description", description)],
                client_state,
            )?,
        }))
    };
    if q.response_type.as_deref() != Some("code") {
        return redirect(
            "unsupported_response_type",
            "only response_type=code is supported",
        );
    }
    if q.code_challenge_method.as_deref() != Some("S256") {
        return redirect(
            "invalid_request",
            "PKCE with code_challenge_method=S256 is required",
        );
    }
    let Some(challenge) = q
        .code_challenge
        .as_deref()
        .filter(|c| url_safe(c, 43, 43, &[]))
    else {
        return redirect(
            "invalid_request",
            "code_challenge must be a base64url SHA-256 (43 characters)",
        );
    };
    let Some(client_state) = client_state.filter(|s| s.len() >= 16) else {
        return redirect(
            "invalid_request",
            "state is required: at least 16 random characters",
        );
    };
    let requested: Vec<&str> = match q.scope.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(scope) => scope.split(' ').filter(|s| !s.is_empty()).collect(),
        None => client.scopes.to_vec(),
    };
    if requested.iter().any(|s| !client.scopes.contains(s)) {
        return redirect(
            "invalid_scope",
            "a requested scope is not available to this client",
        );
    }
    let mut scopes: Vec<&str> = requested;
    scopes.sort_unstable();
    scopes.dedup();
    Ok(Ok(Valid {
        client,
        redirect_uri: redirect_uri.to_owned(),
        challenge: challenge.to_owned(),
        state: client_state.to_owned(),
        scope: scopes.join(" "),
    }))
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Checked {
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
async fn check_request(
    State(state): State<AppState>,
    Query(q): Query<AuthorizeRequest>,
) -> ApiResult<Json<Checked>> {
    Ok(Json(match validate(&state, &q)? {
        Ok(v) => Checked::Ask {
            client_id: v.client.id,
            client_name: v.client.name,
            scope: v.scope.split(' ').map(str::to_owned).collect(),
        },
        Err(Refusal::Shown(error, message)) => Checked::Refused { error, message },
        Err(Refusal::Redirected { redirect }) => Checked::Redirect { redirect },
    }))
}

#[derive(Deserialize)]
struct Answer {
    #[serde(flatten)]
    request: AuthorizeRequest,
    approve: bool,
}

#[derive(Serialize)]
struct Answered {
    /// Where the page sends the browser: the client's redirect URI with the answer.
    redirect: String,
}

/// The signed-in person's answer. Approving issues a one-time code for the client.
async fn answer(
    State(state): State<AppState>,
    Auth(user): Auth,
    ip: ClientIp,
    Json(body): Json<Answer>,
) -> ApiResult<Json<Answered>> {
    check(&state.limits.oauth, &ip.0)?;
    let v = match validate(&state, &body.request)? {
        Ok(v) => v,
        Err(Refusal::Shown(error, message)) => return Err(ApiError::bad(error, message)),
        Err(Refusal::Redirected { redirect }) => return Ok(Json(Answered { redirect })),
    };
    if !body.approve {
        let redirect = answer_url(
            &state,
            &v.redirect_uri,
            &[
                ("error", "access_denied"),
                ("error_description", "the person declined"),
            ],
            Some(&v.state),
        )?;
        return Ok(Json(Answered { redirect }));
    }
    let (code, hash) = crypto::token("");
    sqlx::query(
        "INSERT INTO oauth_codes (code_hash, client_id, user_id, challenge, redirect_uri, scope, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(secs => $7))",
    )
    .bind(&hash[..])
    .bind(v.client.id)
    .bind(user.id)
    .bind(&v.challenge)
    .bind(&v.redirect_uri)
    .bind(&v.scope)
    .bind(CODE_SECONDS as f64)
    .execute(&state.db)
    .await?;
    Ok(Json(Answered {
        redirect: answer_url(&state, &v.redirect_uri, &[("code", &code)], Some(&v.state))?,
    }))
}

// ---- The token endpoint --------------------------------------------------------------------

/// An error as RFC 6749 §5.2 shapes it.
pub struct OAuthError {
    status: StatusCode,
    error: &'static str,
    description: &'static str,
}

impl OAuthError {
    fn new(error: &'static str, description: &'static str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            error,
            description,
        }
    }

    fn grant(description: &'static str) -> Self {
        Self::new("invalid_grant", description)
    }
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        let mut response = (
            self.status,
            Json(json!({ "error": self.error, "error_description": self.description })),
        )
            .into_response();
        if self.status == StatusCode::UNAUTHORIZED {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static("Basic realm=\"romevi\""),
            );
        }
        response
    }
}

impl From<ApiError> for OAuthError {
    fn from(e: ApiError) -> Self {
        match e {
            ApiError::RateLimited => Self {
                status: StatusCode::TOO_MANY_REQUESTS,
                error: "slow_down",
                description: "too many requests; try again shortly",
            },
            other => {
                tracing::error!(error = ?other, "token request failed");
                Self {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    error: "server_error",
                    description: "the portal could not answer; try again",
                }
            }
        }
    }
}

impl From<sqlx::Error> for OAuthError {
    fn from(e: sqlx::Error) -> Self {
        ApiError::from(e).into()
    }
}

#[derive(Deserialize)]
struct TokenForm {
    grant_type: Option<String>,
    client_id: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    /// An extension: what the client calls this computer, shown in the account's list
    /// ("ROME VI launcher on Windows"). Only on the first exchange.
    device: Option<String>,
}

#[derive(Serialize)]
pub struct TokenResponse {
    access_token: String,
    token_type: &'static str,
    expires_in: i64,
    refresh_token: String,
    scope: String,
}

fn no_store(body: TokenResponse) -> Response {
    let mut response = Json(body).into_response();
    let h = response.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    response
}

async fn token(
    State(state): State<AppState>,
    ip: ClientIp,
    Form(form): Form<TokenForm>,
) -> Result<Response, OAuthError> {
    check(&state.limits.oauth, &ip.0)?;
    let Some(client) = form.client_id.as_deref().and_then(client) else {
        return Err(OAuthError {
            status: StatusCode::UNAUTHORIZED,
            error: "invalid_client",
            description: "unknown client_id",
        });
    };
    match form.grant_type.as_deref() {
        Some("authorization_code") => exchange_code(&state, ip, client, form).await,
        Some("refresh_token") => refresh(&state, client, form).await,
        Some(_) => Err(OAuthError::new(
            "unsupported_grant_type",
            "use authorization_code or refresh_token",
        )),
        None => Err(OAuthError::new("invalid_request", "grant_type is required")),
    }
}

async fn enabled_user(state: &AppState, id: Uuid) -> Result<Option<User>, OAuthError> {
    Ok(sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, u.id AS session_id FROM users u WHERE u.id = $1 AND u.disabled_at IS NULL"
    ))
    .bind(id)
    .fetch_optional(&state.db)
    .await?)
}

/// A new access token for a grant.
async fn access_token<'e>(
    db: impl sqlx::PgExecutor<'e>,
    grant: Uuid,
) -> Result<String, OAuthError> {
    let (token, hash) = crypto::token(ACCESS_PREFIX);
    sqlx::query("INSERT INTO oauth_access_tokens (token_hash, grant_id, expires_at) VALUES ($1, $2, now() + make_interval(secs => $3))")
        .bind(&hash[..])
        .bind(grant)
        .bind(ACCESS_SECONDS as f64)
        .execute(db)
        .await?;
    Ok(token)
}

async fn exchange_code(
    state: &AppState,
    ip: ClientIp,
    client: &'static Client,
    form: TokenForm,
) -> Result<Response, OAuthError> {
    let (Some(code), Some(verifier), Some(redirect_uri)) = (
        form.code.as_deref(),
        form.code_verifier.as_deref(),
        form.redirect_uri.as_deref(),
    ) else {
        return Err(OAuthError::new(
            "invalid_request",
            "code, code_verifier and redirect_uri are required",
        ));
    };
    let expired = || OAuthError::grant("this sign-in has expired; sign in again");
    if code.len() > 128 || !url_safe(verifier, 43, 128, b".~") {
        return Err(expired());
    }
    let hash = crypto::sha256(code.as_bytes());
    // Taken in one statement, so a code works once even when two requests race.
    let row: Option<(String, Uuid, String, String, String)> = sqlx::query_as(
        "DELETE FROM oauth_codes WHERE code_hash = $1 AND expires_at > now() \
         RETURNING client_id, user_id, challenge, redirect_uri, scope",
    )
    .bind(&hash[..])
    .fetch_optional(&state.db)
    .await?;
    let (client_id, user_id, challenge, expected_redirect, scope) = row.ok_or_else(expired)?;
    let expected = URL_SAFE_NO_PAD.encode(crypto::sha256(verifier.as_bytes()));
    if client_id != client.id
        || expected_redirect != redirect_uri
        || !bool::from(expected.as_bytes().ct_eq(challenge.as_bytes()))
    {
        return Err(expired());
    }
    let user = enabled_user(state, user_id).await?.ok_or_else(expired)?;
    let device: Option<String> = form
        .device
        .map(|d| {
            d.chars()
                .filter(|c| !c.is_control())
                .take(64)
                .collect::<String>()
        })
        .filter(|d| !d.trim().is_empty());

    let grant = Uuid::now_v7();
    let (refresh_token, refresh_hash) = crypto::token(REFRESH_PREFIX);
    let mut tx = state.db.begin().await?;
    sqlx::query(
        "INSERT INTO oauth_grants (id, user_id, client_id, scope, device, refresh_hash, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(days => $7))",
    )
    .bind(grant)
    .bind(user.id)
    .bind(client.id)
    .bind(&scope)
    .bind(&device)
    .bind(&refresh_hash[..])
    .bind(GRANT_IDLE_DAYS as i32)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM oauth_grants WHERE id IN (SELECT id FROM oauth_grants WHERE user_id = $1 AND client_id = $2 \
         ORDER BY last_seen_at DESC OFFSET $3)",
    )
    .bind(user.id)
    .bind(client.id)
    .bind(MAX_GRANTS)
    .execute(&mut *tx)
    .await?;
    let access_token = access_token(&mut *tx, grant).await?;
    tx.commit().await?;
    session::audit(
        state,
        Some(user.id),
        Some(ip),
        "oauth.granted",
        json!({ "client": client.id, "scope": scope, "device": device }),
    )
    .await;
    Ok(no_store(TokenResponse {
        access_token,
        token_type: "Bearer",
        expires_in: ACCESS_SECONDS,
        refresh_token,
        scope,
    }))
}

async fn refresh(
    state: &AppState,
    client: &'static Client,
    form: TokenForm,
) -> Result<Response, OAuthError> {
    let Some(presented) = form.refresh_token.as_deref() else {
        return Err(OAuthError::new(
            "invalid_request",
            "refresh_token is required",
        ));
    };
    let signed_out = || OAuthError::grant("this sign-in has ended; sign in again");
    if !presented.starts_with(REFRESH_PREFIX) || presented.len() > 128 {
        return Err(signed_out());
    }
    let old = crypto::sha256(presented.as_bytes());
    let (new_token, new_hash) = crypto::token(REFRESH_PREFIX);
    let mut tx = state.db.begin().await?;
    // Rotated in one statement: of two requests with the same token, one wins.
    let rotated: Option<(Uuid, Uuid, String)> = sqlx::query_as(
        "UPDATE oauth_grants SET previous_refresh_hash = refresh_hash, refresh_hash = $2, last_seen_at = now(), \
         expires_at = now() + make_interval(days => $4) \
         WHERE refresh_hash = $1 AND client_id = $3 AND expires_at > now() RETURNING id, user_id, scope",
    )
    .bind(&old[..])
    .bind(&new_hash[..])
    .bind(client.id)
    .bind(GRANT_IDLE_DAYS as i32)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((grant, user_id, scope)) = rotated else {
        // A refresh token that was already used: someone else has a copy. End the grant.
        let ended: Option<Uuid> = sqlx::query_scalar(
            "DELETE FROM oauth_grants WHERE previous_refresh_hash = $1 RETURNING user_id",
        )
        .bind(&old[..])
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        if let Some(user_id) = ended {
            session::audit(
                state,
                Some(user_id),
                None,
                "oauth.reused_refresh_token",
                json!({ "client": client.id }),
            )
            .await;
        }
        return Err(signed_out());
    };
    if enabled_user(state, user_id).await?.is_none() {
        return Err(signed_out());
    }
    let access_token = access_token(&mut *tx, grant).await?;
    tx.commit().await?;
    Ok(no_store(TokenResponse {
        access_token,
        token_type: "Bearer",
        expires_in: ACCESS_SECONDS,
        refresh_token: new_token,
        scope,
    }))
}

#[derive(Deserialize)]
struct RevokeForm {
    token: Option<String>,
}

/// RFC 7009. Either token ends the whole grant. The answer is 200 whether or not the token was
/// live, so it tells nothing about tokens.
async fn revoke(
    State(state): State<AppState>,
    ip: ClientIp,
    Form(form): Form<RevokeForm>,
) -> Result<StatusCode, OAuthError> {
    check(&state.limits.oauth, &ip.0)?;
    let Some(token) = form.token.filter(|t| t.len() <= 128) else {
        return Err(OAuthError::new("invalid_request", "token is required"));
    };
    let hash = crypto::sha256(token.as_bytes());
    sqlx::query(
        "DELETE FROM oauth_grants WHERE refresh_hash = $1 \
         OR id = (SELECT grant_id FROM oauth_access_tokens WHERE token_hash = $1)",
    )
    .bind(&hash[..])
    .execute(&state.db)
    .await?;
    Ok(StatusCode::OK)
}

// ---- Using an access token -----------------------------------------------------------------

/// The access token in `Authorization: Bearer …`, if the request carries one.
pub fn bearer(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| t.starts_with(ACCESS_PREFIX) && t.len() <= 128)
}

/// The person an access token speaks for, if it is live and was granted `scope`. `session_id`
/// is the grant's id.
pub async fn user_for(
    headers: &axum::http::HeaderMap,
    state: &AppState,
    scope: &str,
) -> ApiResult<Option<User>> {
    let Some(token) = bearer(headers) else {
        return Ok(None);
    };
    let hash = crypto::sha256(token.as_bytes());
    Ok(sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, g.id AS session_id FROM oauth_access_tokens a \
         JOIN oauth_grants g ON g.id = a.grant_id JOIN users u ON u.id = g.user_id \
         WHERE a.token_hash = $1 AND a.expires_at > now() AND g.expires_at > now() AND u.disabled_at IS NULL \
         AND $2 = ANY(string_to_array(g.scope, ' '))"
    ))
    .bind(&hash[..])
    .bind(scope)
    .fetch_optional(&state.db)
    .await?)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_loopback_callbacks_are_taken() {
        assert!(super::loopback("http://127.0.0.1:53682/callback"));
        assert!(super::loopback("http://[::1]:53682/callback"));
        for bad in [
            "https://127.0.0.1:53682/callback",
            "http://localhost:53682/callback",
            "http://127.0.0.1/callback",
            "http://127.0.0.1:80/callback",
            "http://127.0.0.1:53682/other",
            "http://127.0.0.1:53682/callback?x=1",
            "http://evil.example:53682/callback",
            "http://user@127.0.0.1:53682/callback",
        ] {
            assert!(!super::loopback(bad), "{bad}");
        }
    }

    #[test]
    fn every_client_has_a_known_scope() {
        for c in super::CLIENTS {
            assert!(
                !c.scopes.is_empty() && c.scopes.iter().all(|s| *s == super::SCOPE_LAUNCHER),
                "{}",
                c.id
            );
        }
    }
}
