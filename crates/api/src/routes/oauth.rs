//! Sign in with Google, Discord or Steam, and linking those to an account.
//!
//! - Google and Discord: OAuth 2 authorization code flow; Google also with PKCE.
//! - Steam: OpenID 2.0, each answer checked back with Steam (`check_authentication`).
//!
//! The `state` value is random, stored (hashed) with what the round trip is for, single use, and
//! also put in a cookie: a callback is accepted only in the browser that started it, which stops
//! an attacker from signing someone into the attacker's account.
//!
//! A provider account is never joined to an existing account because the emails match (that
//! would let whoever controls a provider account with your address take over yours). A new
//! provider sign-in picks a username first; linking is done from a signed-in account.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::crypto;
use crate::error::{is_unique, ApiError, ApiResult};
use crate::http::{self, ClientIp};
use crate::limits::check;
use crate::routes::auth::{self as auth_routes, Me};
use crate::session::{self, Auth, MaybeAuth};
use crate::state::AppState;
use crate::validate;

const STATE_COOKIE: &str = "__Host-romevi_oauth";
const SIGNUP_COOKIE: &str = "__Host-romevi_signup";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/oauth/providers", get(providers))
        .route("/oauth/{provider}/start", get(start))
        .route("/oauth/{provider}/callback", get(callback))
        .route("/signup", get(pending_signup).post(complete_signup))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Provider {
    Google,
    Discord,
    Steam,
}

impl Provider {
    fn parse(s: &str) -> ApiResult<Self> {
        match s {
            "google" => Ok(Self::Google),
            "discord" => Ok(Self::Discord),
            "steam" => Ok(Self::Steam),
            _ => Err(ApiError::NotFound),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Discord => "discord",
            Self::Steam => "steam",
        }
    }

    fn enabled(self, state: &AppState) -> bool {
        match self {
            Self::Google => state.config.google.is_some(),
            Self::Discord => state.config.discord.is_some(),
            Self::Steam => state.config.steam_enabled,
        }
    }
}

fn callback_url(state: &AppState, provider: Provider) -> String {
    state.config.link(&format!("/api/v1/auth/oauth/{}/callback", provider.id()))
}

async fn providers(State(state): State<AppState>) -> Json<Vec<&'static str>> {
    Json(
        [Provider::Google, Provider::Discord, Provider::Steam]
            .into_iter()
            .filter(|p| p.enabled(&state))
            .map(Provider::id)
            .collect(),
    )
}

#[derive(Deserialize)]
struct StartQuery {
    #[serde(default)]
    intent: Option<String>,
}

async fn start(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    ip: ClientIp,
    MaybeAuth(user): MaybeAuth,
    Query(q): Query<StartQuery>,
) -> ApiResult<Response> {
    check(&state.limits.auth, &ip.0)?;
    let provider = Provider::parse(&provider)?;
    if !provider.enabled(&state) {
        return Err(ApiError::Unavailable("this sign-in method"));
    }
    let link = q.intent.as_deref() == Some("link");
    let user_id = match (link, &user) {
        (true, Some(u)) => Some(u.id),
        (true, None) => return Err(ApiError::Unauthorized),
        (false, _) => None,
    };
    let (raw_state, state_hash) = crypto::token("");
    let verifier = (provider == Provider::Google).then(|| URL_SAFE_NO_PAD.encode(crypto::random_bytes::<32>()));
    sqlx::query(
        "INSERT INTO oauth_states (state_hash, provider, intent, user_id, pkce_verifier, expires_at) \
         VALUES ($1, $2, $3, $4, $5, now() + interval '10 minutes')",
    )
    .bind(&state_hash[..])
    .bind(provider.id())
    .bind(if link { "link" } else { "login" })
    .bind(user_id)
    .bind(&verifier)
    .execute(&state.db)
    .await?;

    let redirect = callback_url(&state, provider);
    let mut url = match provider {
        Provider::Google => url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth"),
        Provider::Discord => url::Url::parse("https://discord.com/oauth2/authorize"),
        Provider::Steam => url::Url::parse("https://steamcommunity.com/openid/login"),
    }
    .map_err(anyhow::Error::from)?;
    {
        let mut p = url.query_pairs_mut();
        match provider {
            Provider::Google | Provider::Discord => {
                let client = if provider == Provider::Google { &state.config.google } else { &state.config.discord };
                let client = client.as_ref().ok_or(ApiError::Unavailable("this sign-in method"))?;
                p.append_pair("response_type", "code")
                    .append_pair("client_id", &client.id)
                    .append_pair("redirect_uri", &redirect)
                    .append_pair("state", &raw_state);
                if provider == Provider::Google {
                    let challenge = URL_SAFE_NO_PAD.encode(crypto::sha256(verifier.as_deref().unwrap_or_default().as_bytes()));
                    p.append_pair("scope", "openid email profile")
                        .append_pair("code_challenge", &challenge)
                        .append_pair("code_challenge_method", "S256")
                        .append_pair("prompt", "select_account");
                } else {
                    p.append_pair("scope", "identify email").append_pair("prompt", "none");
                }
            }
            Provider::Steam => {
                p.append_pair("openid.ns", "http://specs.openid.net/auth/2.0")
                    .append_pair("openid.mode", "checkid_setup")
                    .append_pair("openid.return_to", &format!("{redirect}?state={raw_state}"))
                    .append_pair("openid.realm", &state.config.origin())
                    .append_pair("openid.identity", "http://specs.openid.net/auth/2.0/identifier_select")
                    .append_pair("openid.claimed_id", "http://specs.openid.net/auth/2.0/identifier_select");
            }
        }
    }
    let mut response = StatusCode::SEE_OTHER.into_response();
    let headers = response.headers_mut();
    headers.insert(axum::http::header::LOCATION, url.as_str().parse().map_err(anyhow::Error::from)?);
    headers.append(axum::http::header::SET_COOKIE, http::set_cookie(STATE_COOKIE, &raw_state, 600));
    Ok(response)
}

/// Who the provider says signed in.
struct Identity {
    subject: String,
    email: Option<String>,
    email_verified: bool,
    display_name: Option<String>,
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: Zeroizing<String>,
}

async fn exchange_code(
    state: &AppState,
    provider: Provider,
    code: &str,
    verifier: Option<String>,
) -> anyhow::Result<Identity> {
    let (client, token_url) = match provider {
        Provider::Google => (&state.config.google, "https://oauth2.googleapis.com/token"),
        Provider::Discord => (&state.config.discord, "https://discord.com/api/oauth2/token"),
        Provider::Steam => anyhow::bail!("steam has no code"),
    };
    let client = client.as_ref().ok_or_else(|| anyhow::anyhow!("provider not configured"))?;
    let redirect = callback_url(state, provider);
    // Built in a block: the serializer is not Send and must not live across an await.
    let form = {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        form.append_pair("grant_type", "authorization_code")
            .append_pair("code", code)
            .append_pair("redirect_uri", &redirect)
            .append_pair("client_id", &client.id)
            .append_pair("client_secret", &client.secret);
        if let Some(v) = &verifier {
            form.append_pair("code_verifier", v);
        }
        form.finish()
    };
    let token: TokenAnswer = state
        .http
        .post(token_url)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    match provider {
        Provider::Google => {
            #[derive(Deserialize)]
            struct Info {
                sub: String,
                email: Option<String>,
                #[serde(default)]
                email_verified: bool,
                name: Option<String>,
            }
            let info: Info = state
                .http
                .get("https://openidconnect.googleapis.com/v1/userinfo")
                .bearer_auth(token.access_token.as_str())
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            Ok(Identity { subject: info.sub, email: info.email, email_verified: info.email_verified, display_name: info.name })
        }
        Provider::Discord => {
            #[derive(Deserialize)]
            struct Info {
                id: String,
                username: String,
                global_name: Option<String>,
                email: Option<String>,
                #[serde(default)]
                verified: bool,
            }
            let info: Info = state
                .http
                .get("https://discord.com/api/users/@me")
                .bearer_auth(token.access_token.as_str())
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            Ok(Identity {
                subject: info.id,
                email: info.email,
                email_verified: info.verified,
                display_name: info.global_name.or(Some(info.username)),
            })
        }
        Provider::Steam => unreachable!("handled above"),
    }
}

/// Checks a Steam OpenID answer with Steam itself and returns the SteamID64.
async fn verify_steam(state: &AppState, params: &[(String, String)], raw_state: &str) -> anyhow::Result<Identity> {
    let get = |k: &str| params.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
    anyhow::ensure!(get("openid.mode") == Some("id_res"), "not an id_res answer");
    anyhow::ensure!(get("openid.op_endpoint") == Some("https://steamcommunity.com/openid/login"), "wrong endpoint");
    let expected_return = format!("{}?state={raw_state}", callback_url(state, Provider::Steam));
    anyhow::ensure!(get("openid.return_to") == Some(expected_return.as_str()), "wrong return_to");
    let claimed = get("openid.claimed_id").unwrap_or_default();
    anyhow::ensure!(get("openid.identity") == Some(claimed), "identity mismatch");
    let steam_id = claimed
        .strip_prefix("https://steamcommunity.com/openid/id/")
        .filter(|id| id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| anyhow::anyhow!("not a Steam id"))?
        .to_owned();
    let form = {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in params.iter().filter(|(k, _)| k.starts_with("openid.")) {
            form.append_pair(k, if k == "openid.mode" { "check_authentication" } else { v });
        }
        form.finish()
    };
    let answer = state
        .http
        .post("https://steamcommunity.com/openid/login")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form)
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    anyhow::ensure!(answer.lines().any(|l| l.trim() == "is_valid:true"), "Steam did not confirm the sign-in");
    let mut display_name = None;
    if let Some(key) = &state.config.steam_api_key {
        #[derive(Deserialize)]
        struct Summary {
            response: Players,
        }
        #[derive(Deserialize)]
        struct Players {
            players: Vec<Player>,
        }
        #[derive(Deserialize)]
        struct Player {
            personaname: String,
        }
        let url = format!(
            "https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?key={}&steamids={steam_id}",
            key.as_str()
        );
        if let Ok(response) = state.http.get(url).send().await
            && let Ok(s) = response.json::<Summary>().await {
                display_name = s.response.players.into_iter().next().map(|p| p.personaname);
            }
    }
    Ok(Identity { subject: steam_id, email: None, email_verified: false, display_name })
}

async fn callback(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    ip: ClientIp,
    headers: HeaderMap,
    MaybeAuth(current): MaybeAuth,
    Query(params): Query<Vec<(String, String)>>,
) -> ApiResult<Response> {
    let provider = Provider::parse(&provider)?;
    let get = |k: &str| params.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    let fail = |code: &str| {
        session::with_cookie(http::redirect(&state, &format!("/login?error={code}")), http::clear_cookie(STATE_COOKIE))
    };
    let Some(raw_state) = get("state") else { return Ok(fail("oauth_state")) };
    let cookie = http::cookie(&headers, STATE_COOKIE).unwrap_or_default();
    if !crypto::same(cookie.as_bytes(), raw_state.as_bytes()) {
        return Ok(fail("oauth_state"));
    }
    let stored: Option<(String, Option<Uuid>, Option<String>)> = sqlx::query_as(
        "DELETE FROM oauth_states WHERE state_hash = $1 AND provider = $2 AND expires_at > now() \
         RETURNING intent, user_id, pkce_verifier",
    )
    .bind(&crypto::sha256(raw_state.as_bytes())[..])
    .bind(provider.id())
    .fetch_optional(&state.db)
    .await?;
    let Some((intent, link_user, verifier)) = stored else { return Ok(fail("oauth_state")) };
    if get("error").is_some() {
        return Ok(fail("oauth_cancelled"));
    }
    let identity = match provider {
        Provider::Steam => verify_steam(&state, &params, &raw_state).await,
        _ => match get("code") {
            Some(code) => exchange_code(&state, provider, &code, verifier).await,
            None => return Ok(fail("oauth_failed")),
        },
    };
    let identity = match identity {
        Ok(i) => i,
        Err(error) => {
            tracing::warn!(%error, provider = provider.id(), "provider sign-in failed");
            return Ok(fail("oauth_failed"));
        }
    };

    let response = if intent == "link" {
        // The same person must still be signed in.
        match (link_user, current) {
            (Some(expected), Some(user)) if user.id == expected => link(&state, ip, provider, &identity, user.id).await?,
            _ => http::redirect(&state, "/login?error=oauth_state"),
        }
    } else {
        sign_in(&state, ip, &headers, provider, identity).await?
    };
    Ok(session::with_cookie(response, http::clear_cookie(STATE_COOKIE)))
}

async fn link(state: &AppState, ip: ClientIp, provider: Provider, identity: &Identity, user_id: Uuid) -> ApiResult<Response> {
    let result = sqlx::query(
        "INSERT INTO identities (provider, subject, user_id, email, display_name) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(provider.id())
    .bind(&identity.subject)
    .bind(user_id)
    .bind(&identity.email)
    .bind(&identity.display_name)
    .execute(&state.db)
    .await;
    let target = match result {
        Ok(_) => {
            session::audit(state, Some(user_id), Some(ip), "identity.linked", json!({ "provider": provider.id() })).await;
            format!("/account?linked={}", provider.id())
        }
        Err(e) if is_unique(&e, "identities_pkey") => "/account?link_error=taken".into(),
        Err(e) if is_unique(&e, "identities_user_id_provider_key") => "/account?link_error=already_linked".into(),
        Err(e) => return Err(e.into()),
    };
    Ok(http::redirect(state, &target))
}

async fn sign_in(
    state: &AppState,
    ip: ClientIp,
    headers: &HeaderMap,
    provider: Provider,
    identity: Identity,
) -> ApiResult<Response> {
    let existing: Option<(Uuid, bool)> = sqlx::query_as(
        "SELECT u.id, u.disabled_at IS NOT NULL FROM identities i JOIN users u ON u.id = i.user_id \
         WHERE i.provider = $1 AND i.subject = $2",
    )
    .bind(provider.id())
    .bind(&identity.subject)
    .fetch_optional(&state.db)
    .await?;
    match existing {
        Some((_, true)) => Ok(http::redirect(state, "/login?error=disabled")),
        Some((user_id, false)) => {
            let cookie = session::start(state, user_id, ip, headers).await?;
            session::audit(state, Some(user_id), Some(ip), "login", json!({ "method": provider.id() })).await;
            Ok(session::with_cookie(http::redirect(state, "/"), cookie))
        }
        None => {
            let (token, hash) = crypto::token("");
            sqlx::query(
                "INSERT INTO oauth_signups (token_hash, provider, subject, email, email_verified, display_name, expires_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, now() + interval '30 minutes')",
            )
            .bind(&hash[..])
            .bind(provider.id())
            .bind(&identity.subject)
            .bind(identity.email.as_deref().map(str::to_lowercase))
            .bind(identity.email_verified)
            .bind(&identity.display_name)
            .execute(&state.db)
            .await?;
            Ok(session::with_cookie(
                http::redirect(state, "/signup/complete"),
                http::set_cookie(SIGNUP_COOKIE, &token, 1800),
            ))
        }
    }
}

#[derive(Serialize)]
struct Pending {
    provider: String,
    email: Option<String>,
    email_verified: bool,
    display_name: Option<String>,
    suggested_username: Option<String>,
}

fn suggest(display_name: Option<&str>) -> Option<String> {
    let base: String = display_name?
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let base: String = base.chars().take(20).collect();
    (base.len() >= 3).then_some(base)
}

async fn pending_signup(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Pending>> {
    let token = http::cookie(&headers, SIGNUP_COOKIE).ok_or(ApiError::NotFound)?;
    let row: Option<(String, Option<String>, bool, Option<String>)> = sqlx::query_as(
        "SELECT provider, email::text, email_verified, display_name FROM oauth_signups WHERE token_hash = $1 AND expires_at > now()",
    )
    .bind(&crypto::sha256(token.as_bytes())[..])
    .fetch_optional(&state.db)
    .await?;
    let (provider, email, email_verified, display_name) = row.ok_or(ApiError::NotFound)?;
    let mut suggested = suggest(display_name.as_deref());
    if let Some(s) = &suggested
        && state.names.may_have_username(s) {
            suggested = None;
        }
    Ok(Json(Pending { provider, email, email_verified, display_name, suggested_username: suggested }))
}

/// provider, subject, email, email verified, display name
type PendingRow = (String, String, Option<String>, bool, Option<String>);

#[derive(Deserialize)]
struct Complete {
    username: String,
    nickname: String,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    password: Option<Zeroizing<String>>,
}

async fn complete_signup(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    Json(body): Json<Complete>,
) -> ApiResult<Response> {
    check(&state.limits.auth, &ip.0)?;
    let token = http::cookie(&headers, SIGNUP_COOKIE).ok_or(ApiError::bad("signup_expired", "start again from the sign-in page"))?;
    let username = validate::username(&body.username)?;
    let nickname = validate::nickname(&body.nickname)?;
    let email = body.email.as_deref().filter(|e| !e.trim().is_empty()).map(validate::email).transpose()?;
    let password_hash = match body.password.filter(|p| !p.is_empty()) {
        Some(p) => {
            validate::password(&p, &username)?;
            Some(crypto::hash_password(p).await?)
        }
        None => None,
    };

    let mut tx = state.db.begin().await?;
    let pending: Option<PendingRow> = sqlx::query_as(
        "DELETE FROM oauth_signups WHERE token_hash = $1 AND expires_at > now() \
         RETURNING provider, subject, email::text, email_verified, display_name",
    )
    .bind(&crypto::sha256(token.as_bytes())[..])
    .fetch_optional(&mut *tx)
    .await?;
    let (provider, subject, provider_email, provider_verified, display_name) =
        pending.ok_or(ApiError::bad("signup_expired", "start again from the sign-in page"))?;
    // The address counts as confirmed only if it is the one the provider vouched for.
    let verified = provider_verified && email.is_some() && email == provider_email;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, username, email, email_verified_at, nickname, password_hash) \
         VALUES ($1, $2, $3, CASE WHEN $4 THEN now() END, $5, $6)",
    )
    .bind(id)
    .bind(&username)
    .bind(&email)
    .bind(verified)
    .bind(&nickname)
    .bind(&password_hash)
    .execute(&mut *tx)
    .await
    .map_err(auth_routes::taken)?;
    sqlx::query("INSERT INTO identities (provider, subject, user_id, email, display_name) VALUES ($1, $2, $3, $4, $5)")
        .bind(&provider)
        .bind(&subject)
        .bind(id)
        .bind(&provider_email)
        .bind(&display_name)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if is_unique(&e, "identities_pkey") {
                ApiError::conflict("identity_taken", "that account was just linked elsewhere; sign in instead")
            } else {
                e.into()
            }
        })?;
    tx.commit().await?;
    state.names.add(Some(&username), email.as_deref());
    if let (Some(email), false) = (&email, verified) {
        auth_routes::send_verification(&state, id, email).await?;
    }
    session::audit(&state, Some(id), Some(ip), "account.created", json!({ "method": provider })).await;
    let cookie = session::start(&state, id, ip, &headers).await?;
    let user = auth_routes::user_by_id(&state, id).await?;
    let response = (StatusCode::CREATED, Json(Me { user: Some(user) })).into_response();
    let response = session::with_cookie(response, cookie);
    Ok(session::with_cookie(response, http::clear_cookie(SIGNUP_COOKIE)))
}

/// `DELETE /account/identities/{provider}`, here because it shares the provider rules.
pub async fn unlink(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(provider): Path<String>,
) -> ApiResult<StatusCode> {
    let provider = Provider::parse(&provider)?;
    let mut tx = state.db.begin().await?;
    let others: i64 = sqlx::query_scalar("SELECT count(*) FROM identities WHERE user_id = $1 AND provider <> $2")
        .bind(user.id)
        .bind(provider.id())
        .fetch_one(&mut *tx)
        .await?;
    if others == 0 && !user.has_password {
        return Err(ApiError::conflict("last_sign_in", "set a password or link another account first, or you could not sign in"));
    }
    let gone = sqlx::query("DELETE FROM identities WHERE user_id = $1 AND provider = $2")
        .bind(user.id)
        .bind(provider.id())
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    tx.commit().await?;
    session::audit(&state, Some(user.id), Some(ip), "identity.unlinked", json!({ "provider": provider.id() })).await;
    Ok(StatusCode::NO_CONTENT)
}
