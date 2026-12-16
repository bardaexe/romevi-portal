// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Profile sharing: a game server's script asks for some of a player's profile fields
//! (`avatar`, `username`, `nickname`, `email`, `about`), and the player decides what it gets,
//! per server and per field. The values always come from here, never from the player's PC.
//!
//! **Decisions** (`profile_shares`): per (player, server, field), `shared`, `refused` or
//! `never`; no row is undecided. Only `shared` fields are ever answered, and `email` only while
//! it is verified.
//!
//! **Asking** (`POST /game/profiles`, the server's license): the server names the player by
//! their portal account. It may ask only about a player on it now: the player's newest play
//! session (`play_sessions`, made when their launcher got a join ticket naming this server) is
//! on this server, and it started moments ago or the server's heartbeats list the player. A
//! field that is undecided, or refused and not yet asked in this session, is put to the player
//! (`profile_requests`): at most once per field per session, never after `never`. The answer
//! is then read with `POST /game/profiles/poll` once the player answered or the request
//! expired (two minutes); what is still undecided is refused, and stays askable.
//!
//! **Prompting** (`/launcher/profile-requests/{id}`, the launcher's token): the server tells
//! the player's launcher the request's id over its lease; the launcher reads the request here
//! (the server's name as the portal lists it, never anything the server sent), shows it, and
//! sends the player's answer here.
//!
//! **Afterwards** (`/account/profile-shares`, the browser session): the player sees each server
//! with a switch per field, turns fields on or off (off stops future answers; what a server
//! already got cannot be taken back), and lets a server ask again after "Don't ask again".
//!
//! Profile values are never logged.

use std::collections::BTreeMap;

use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::features::hosting::require_lease;
use crate::identity::Auth;
use crate::identity::LauncherAuth;
use crate::identity::License;
use crate::identity::user::AVATAR_URL_SQL;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// The fields a server may ask for, in the order they are shown.
pub const FIELDS: [&str; 5] = ["avatar", "username", "nickname", "email", "about"];
/// How long the player has to answer a prompt.
pub const ASK_SECONDS: i64 = 120;
/// A play session this new counts as on the server before its heartbeats list the player.
const JOINING_SECONDS: i64 = 180;
/// How recent the server's heartbeat that listed the player must be.
const PRESENCE_SECONDS: i64 = 120;
/// The most requests one poll reads.
const POLL_MAX: usize = 64;

/// `POST /game/profiles` and `/game/profiles/poll`.
pub fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/profiles", post(ask))
        .route("/profiles/poll", post(poll))
}

/// `GET` and `POST /launcher/profile-requests/{id}`.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/profile-requests/{id}", get(prompt).post(answer))
}

/// `/account/profile-shares`.
pub fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/profile-shares", get(list))
        .route("/profile-shares/{server}", put(set))
        .route("/profile-shares/{server}/ask-again", post(ask_again))
}

/// A server's license, limited on its own: a busy server asks for many players at once, which
/// the game API's limit is not sized for.
struct ProfileLicense(License);

impl FromRequestParts<AppState> for ProfileLicense {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        License::checked(parts, state, &state.limits.profiles)
            .await
            .map(ProfileLicense)
    }
}

/// The fields asked for, each once, in [`FIELDS`] order; an unknown one is refused.
fn fields(asked: &[String]) -> ApiResult<Vec<&'static str>> {
    if asked.is_empty() || asked.len() > 16 {
        return Err(ApiError::bad(
            "invalid_field",
            "ask for one or more of avatar, username, nickname, email, about",
        ));
    }
    for field in asked {
        if !FIELDS.contains(&field.as_str()) {
            return Err(ApiError::bad(
                "invalid_field",
                "the fields are avatar, username, nickname, email and about",
            ));
        }
    }
    Ok(FIELDS
        .into_iter()
        .filter(|f| asked.iter().any(|a| a == f))
        .collect())
}

/// What the portal holds of a player, for answers.
#[derive(sqlx::FromRow)]
struct Person {
    username: String,
    nickname: String,
    email: Option<String>,
    email_verified: bool,
    avatar_path: Option<String>,
    about: String,
}

async fn person(state: &AppState, user: Uuid) -> ApiResult<Person> {
    sqlx::query_as::<_, Person>(&format!(
        "SELECT u.username, u.nickname, u.email, u.email_verified_at IS NOT NULL AS email_verified, \
         {AVATAR_URL_SQL} AS avatar_path, u.about FROM users u WHERE u.id = $1",
    ))
    .bind(user)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)
}

/// The player's decisions on one server, by field.
async fn decisions(
    state: &AppState,
    user: Uuid,
    server: Uuid,
) -> ApiResult<BTreeMap<String, String>> {
    Ok(sqlx::query_as::<_, (String, String)>(
        "SELECT field, decision FROM profile_shares WHERE user_id = $1 AND server_id = $2",
    )
    .bind(user)
    .bind(server)
    .fetch_all(&state.db)
    .await?
    .into_iter()
    .collect())
}

/// The answer for `fields`: the shared ones' values, and the rest refused. A shared field the
/// player left empty is `""` (no picture, nothing about themselves).
fn evaluate(
    state: &AppState,
    fields: &[&str],
    decided: &BTreeMap<String, String>,
    person: &Person,
) -> (Map<String, Value>, Vec<&'static str>) {
    let mut profile = Map::new();
    let mut refused = Vec::new();
    for field in FIELDS.into_iter().filter(|f| fields.contains(f)) {
        let value = match field {
            "avatar" => Some(
                person
                    .avatar_path
                    .as_deref()
                    .map(|p| state.config.api_link(p))
                    .unwrap_or_default(),
            ),
            "username" => Some(person.username.clone()),
            "nickname" => Some(person.nickname.clone()),
            "email" => person.email.clone().filter(|_| person.email_verified),
            "about" => Some(person.about.clone()),
            _ => None,
        };
        match (decided.get(field).map(String::as_str), value) {
            (Some("shared"), Some(value)) => {
                profile.insert(field.to_owned(), Value::String(value));
            }
            _ => refused.push(field),
        }
    }
    (profile, refused)
}

/// The player's session on this server, when they are on it now: its id and the fields asked
/// in it.
async fn current_session(
    state: &AppState,
    user: Uuid,
    server: Uuid,
) -> ApiResult<Option<(Uuid, Vec<String>)>> {
    Ok(sqlx::query_as::<_, (Uuid, Vec<String>)>(
        "SELECT p.id, p.asked FROM play_sessions p \
         WHERE p.id = (SELECT id FROM play_sessions WHERE user_id = $1 ORDER BY started_at DESC LIMIT 1) \
         AND p.server_id = $2 \
         AND (p.started_at > now() - make_interval(secs => $3) \
              OR EXISTS (SELECT 1 FROM server_presence sp WHERE sp.user_id = $1 AND sp.server_id = $2 \
                         AND sp.seen_at > now() - make_interval(secs => $4)))",
    )
    .bind(user)
    .bind(server)
    .bind(JOINING_SECONDS as f64)
    .bind(PRESENCE_SECONDS as f64)
    .fetch_optional(&state.db)
    .await?)
}

/// A launcher got a join ticket for `server` (a listed server's portal id): the player's new
/// play session there. An id no server has is ignored.
pub async fn joined(state: &AppState, user: Uuid, server: Uuid) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO play_sessions (id, user_id, server_id) SELECT $1, $2, id FROM servers WHERE id = $3",
    )
    .bind(Uuid::now_v7())
    .bind(user)
    .bind(server)
    .execute(&state.db)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
struct Ask {
    instance_id: Uuid,
    /// The player's portal account id (the `sub` of their join ticket).
    account: String,
    fields: Vec<String>,
    /// Whether the player's launcher can show a prompt (it said so on its lease). False: the
    /// stored decisions only.
    #[serde(default = "yes")]
    prompt: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize)]
struct Pending {
    id: Uuid,
    /// The fields the player is asked about.
    fields: Vec<&'static str>,
    expires_in: i64,
}

#[derive(Serialize)]
struct Asked {
    /// The fields shared now, with their values.
    profile: Map<String, Value>,
    /// The fields not shared now.
    refused: Vec<&'static str>,
    /// The player is being asked: read the answer with `/game/profiles/poll`.
    request: Option<Pending>,
}

async fn ask(
    State(state): State<AppState>,
    ProfileLicense(license): ProfileLicense,
    Json(body): Json<Ask>,
) -> ApiResult<Json<Asked>> {
    require_lease(&state, license.server_id, body.instance_id).await?;
    let wanted = fields(&body.fields)?;
    let account: Uuid = body
        .account
        .trim()
        .parse()
        .map_err(|_| ApiError::bad("invalid_account", "account is a portal account id"))?;
    let Some((session, asked)) = current_session(&state, account, license.server_id).await? else {
        return Err(ApiError::refused(
            "not_on_server",
            "this player is not on this server",
        ));
    };
    let person = person(&state, account).await?;
    let decided = decisions(&state, account, license.server_id).await?;
    let (profile, refused) = evaluate(&state, &wanted, &decided, &person);
    // Undecided, or refused and not asked yet this session. Never "never", never twice in a
    // session, and not an email that could not be shared anyway.
    let to_ask: Vec<&'static str> = if body.prompt {
        refused
            .iter()
            .copied()
            .filter(|f| {
                matches!(decided.get(*f).map(String::as_str), None | Some("refused"))
                    && !asked.iter().any(|a| a == f)
                    && (*f != "email" || person.email_verified)
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut request = None;
    if !to_ask.is_empty() {
        // Marked as asked in the same statement that checks it: two calls at once prompt once.
        let marked = sqlx::query(
            "UPDATE play_sessions SET asked = asked || $2::text[] WHERE id = $1 AND NOT (asked && $2::text[])",
        )
        .bind(session)
        .bind(&to_ask)
        .execute(&state.db)
        .await?
        .rows_affected();
        if marked == 1 {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO profile_requests (id, session_id, user_id, server_id, fields, ask, expires_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(secs => $7))",
            )
            .bind(id)
            .bind(session)
            .bind(account)
            .bind(license.server_id)
            .bind(&wanted)
            .bind(&to_ask)
            .bind(ASK_SECONDS as f64)
            .execute(&state.db)
            .await?;
            request = Some(Pending {
                id,
                fields: to_ask,
                expires_in: ASK_SECONDS,
            });
        }
    }
    Ok(Json(Asked {
        profile,
        refused,
        request,
    }))
}

#[derive(Deserialize)]
struct Poll {
    instance_id: Uuid,
    ids: Vec<Uuid>,
}

#[derive(Serialize)]
struct Polled {
    id: Uuid,
    /// `pending` while the player may still answer; `done` with the answer.
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    profile: Option<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<Vec<&'static str>>,
}

#[derive(Serialize)]
struct PollAnswer {
    /// This server's requests among those asked about; an id it does not have is left out.
    requests: Vec<Polled>,
}

async fn poll(
    State(state): State<AppState>,
    ProfileLicense(license): ProfileLicense,
    Json(body): Json<Poll>,
) -> ApiResult<Json<PollAnswer>> {
    require_lease(&state, license.server_id, body.instance_id).await?;
    if body.ids.len() > POLL_MAX {
        return Err(ApiError::bad(
            "too_many",
            format!("ask about at most {POLL_MAX} requests at once"),
        ));
    }
    let rows = sqlx::query_as::<_, (Uuid, Uuid, Vec<String>, bool)>(
        "SELECT id, user_id, fields, answered_at IS NULL AND expires_at > now() FROM profile_requests \
         WHERE server_id = $1 AND id = ANY($2)",
    )
    .bind(license.server_id)
    .bind(&body.ids)
    .fetch_all(&state.db)
    .await?;
    let mut requests = Vec::with_capacity(rows.len());
    for (id, user, asked, pending) in rows {
        if pending {
            requests.push(Polled {
                id,
                status: "pending",
                profile: None,
                refused: None,
            });
            continue;
        }
        let wanted: Vec<&str> = FIELDS
            .into_iter()
            .filter(|f| asked.iter().any(|a| a == f))
            .collect();
        let person = person(&state, user).await?;
        let decided = decisions(&state, user, license.server_id).await?;
        let (profile, refused) = evaluate(&state, &wanted, &decided, &person);
        requests.push(Polled {
            id,
            status: "done",
            profile: Some(profile),
            refused: Some(refused),
        });
    }
    Ok(Json(PollAnswer { requests }))
}

#[derive(Serialize)]
struct PromptServer {
    id: Uuid,
    /// The server's name as the portal lists it.
    name: String,
}

#[derive(Serialize)]
struct Prompt {
    id: Uuid,
    server: PromptServer,
    /// The fields to ask about, in display order.
    fields: Vec<String>,
    /// Whether the player's email is verified (an unverified one cannot be shared).
    email_verified: bool,
    /// Seconds left to answer.
    expires_in: i64,
}

/// A pending request of the signed-in player's, for the launcher to show.
async fn prompt(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Prompt>> {
    check(&state.limits.profile_answers, &user.id)?;
    let row = sqlx::query_as::<_, (Uuid, String, Vec<String>, bool, i64)>(
        "SELECT s.id, s.name, r.ask, r.answered_at IS NULL AND r.expires_at > now(), \
         greatest(0, ceil(extract(epoch FROM r.expires_at - now())))::bigint \
         FROM profile_requests r JOIN servers s ON s.id = r.server_id WHERE r.id = $1 AND r.user_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let (server_id, name, ask, pending, expires_in) = row;
    if !pending {
        return Err(settled());
    }
    Ok(Json(Prompt {
        id,
        server: PromptServer {
            id: server_id,
            name,
        },
        fields: FIELDS
            .into_iter()
            .filter(|f| ask.iter().any(|a| a == f))
            .map(str::to_owned)
            .collect(),
        email_verified: user.trusted(),
        expires_in,
    }))
}

fn settled() -> ApiError {
    ApiError::conflict(
        "settled",
        "this request was already answered, or it expired",
    )
}

#[derive(Deserialize)]
struct Answer {
    /// The fields the player shares; every other field asked is refused.
    #[serde(default)]
    share: Vec<String>,
    /// "Don't ask again for this server": what is not shared becomes `never`, for every field.
    #[serde(default)]
    never_ask: bool,
    /// Closed without an answer: nothing is stored, and the request ends now.
    #[serde(default)]
    dismiss: bool,
}

/// The player's answer to a pending request.
async fn answer(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Path(id): Path<Uuid>,
    Json(body): Json<Answer>,
) -> ApiResult<StatusCode> {
    check(&state.limits.profile_answers, &user.id)?;
    if body.share.len() > 16 || body.share.iter().any(|f| !FIELDS.contains(&f.as_str())) {
        return Err(ApiError::bad(
            "invalid_field",
            "the fields are avatar, username, nickname, email and about",
        ));
    }
    let mut tx = state.db.begin().await?;
    // Settled in the statement that checks it is pending: an answer counts once.
    let row = sqlx::query_as::<_, (Uuid, Vec<String>)>(
        "UPDATE profile_requests SET answered_at = now() \
         WHERE id = $1 AND user_id = $2 AND answered_at IS NULL AND expires_at > now() \
         RETURNING server_id, ask",
    )
    .bind(id)
    .bind(user.id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((server, ask)) = row else {
        let known: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM profile_requests WHERE id = $1 AND user_id = $2)",
        )
        .bind(id)
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
        return Err(if known { settled() } else { ApiError::NotFound });
    };
    if !body.dismiss {
        let mut decided: Vec<(&str, &str)> = Vec::new();
        for field in FIELDS {
            let asked = ask.iter().any(|a| a == field);
            let shares =
                body.share.iter().any(|s| s == field) && (field != "email" || user.trusted());
            if asked {
                decided.push((
                    field,
                    match (shares, body.never_ask) {
                        (true, _) => "shared",
                        (false, true) => "never",
                        (false, false) => "refused",
                    },
                ));
            } else if body.never_ask {
                decided.push((field, "never"));
            }
        }
        for (field, decision) in decided {
            // "Don't ask again" leaves what the player shares with the server as it is.
            let keep_shared = decision == "never";
            sqlx::query(
                "INSERT INTO profile_shares (user_id, server_id, field, decision) VALUES ($1, $2, $3, $4) \
                 ON CONFLICT (user_id, server_id, field) DO UPDATE SET decision = EXCLUDED.decision, decided_at = now() \
                 WHERE NOT ($5 AND profile_shares.decision = 'shared')",
            )
            .bind(user.id)
            .bind(server)
            .bind(field)
            .bind(decision)
            .bind(keep_shared && !ask.iter().any(|a| a == field))
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct Shares {
    server_id: Uuid,
    /// The server's name as the portal lists it.
    name: String,
    /// Each field's decision: `shared`, `refused` or `never`; a field left out is undecided.
    fields: BTreeMap<String, String>,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

async fn shares(state: &AppState, user: Uuid, server: Option<Uuid>) -> ApiResult<Vec<Shares>> {
    let rows = sqlx::query_as::<_, (Uuid, String, String, String, OffsetDateTime)>(
        "SELECT s.id, s.name, ps.field, ps.decision, ps.decided_at FROM profile_shares ps \
         JOIN servers s ON s.id = ps.server_id WHERE ps.user_id = $1 AND ($2::uuid IS NULL OR ps.server_id = $2) \
         ORDER BY lower(s.name), s.id",
    )
    .bind(user)
    .bind(server)
    .fetch_all(&state.db)
    .await?;
    let mut list: Vec<Shares> = Vec::new();
    for (server_id, name, field, decision, at) in rows {
        match list.last_mut() {
            Some(last) if last.server_id == server_id => {
                last.fields.insert(field, decision);
                last.updated_at = last.updated_at.max(at);
            }
            _ => list.push(Shares {
                server_id,
                name,
                fields: BTreeMap::from([(field, decision)]),
                updated_at: at,
            }),
        }
    }
    Ok(list)
}

/// The servers the player decided something for, with each field's decision.
async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Shares>>> {
    Ok(Json(shares(&state, user.id, None).await?))
}

#[derive(Deserialize)]
struct Set {
    field: String,
    /// `shared` or `refused`.
    decision: String,
}

/// One field on or off for a server the player already decided something for.
async fn set(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(server): Path<Uuid>,
    Json(body): Json<Set>,
) -> ApiResult<Json<Shares>> {
    if !FIELDS.contains(&body.field.as_str()) {
        return Err(ApiError::bad(
            "invalid_field",
            "the fields are avatar, username, nickname, email and about",
        ));
    }
    if !matches!(body.decision.as_str(), "shared" | "refused") {
        return Err(ApiError::bad(
            "invalid_decision",
            "a field is shared or refused",
        ));
    }
    let known: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM profile_shares WHERE user_id = $1 AND server_id = $2)",
    )
    .bind(user.id)
    .bind(server)
    .fetch_one(&state.db)
    .await?;
    if !known {
        return Err(ApiError::NotFound);
    }
    sqlx::query(
        "INSERT INTO profile_shares (user_id, server_id, field, decision) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id, server_id, field) DO UPDATE SET decision = EXCLUDED.decision, decided_at = now()",
    )
    .bind(user.id)
    .bind(server)
    .bind(&body.field)
    .bind(&body.decision)
    .execute(&state.db)
    .await?;
    shares(&state, user.id, Some(server))
        .await?
        .pop()
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// Undoes "Don't ask again": the server may ask about those fields again (they are undecided).
async fn ask_again(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(server): Path<Uuid>,
) -> ApiResult<StatusCode> {
    sqlx::query(
        "DELETE FROM profile_shares WHERE user_id = $1 AND server_id = $2 AND decision = 'never'",
    )
    .bind(user.id)
    .bind(server)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_are_checked_and_put_in_order() {
        let asked = |list: &[&str]| fields(&list.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(
            asked(&["email", "avatar", "email"]).unwrap(),
            vec!["avatar", "email"]
        );
        assert!(asked(&[]).is_err());
        assert!(asked(&["password"]).is_err());
        assert!(asked(&["Email"]).is_err());
    }
}
