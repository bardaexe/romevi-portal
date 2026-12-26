// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game server asks: who its players are (`/game/players`), what they share
//! (`/game/profiles`), and the answers to come (`/game/profiles/poll`).

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use serde_json::{Map, Value};
use uuid::Uuid;

use super::model::{
    Ask, AskPlayers, Asked, Pending, Person, Player, PlayerRow, Players, Poll, PollAnswer, Polled,
};
use super::{ASK_SECONDS, FIELDS, MAX_ASKED, store};
use crate::features::hosting::require_lease;
use crate::identity::License;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// The most requests one poll reads.
const POLL_MAX: usize = 64;
/// The most players one request asks about.
const PLAYERS_MAX: usize = 64;

/// A server's license, limited on its own: a busy server asks for many players at once, which
/// the game API's limit is not sized for.
pub struct ProfileLicense(License);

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

/// A server's license, for asking who joined: a full server starts with all its players at once.
pub struct PlayersLicense(License);

impl FromRequestParts<AppState> for PlayersLicense {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        License::checked(parts, state, &state.limits.players)
            .await
            .map(PlayersLicense)
    }
}

/// Who the players are that joined. One who is not on this server now is left out.
pub async fn players(
    State(state): State<AppState>,
    PlayersLicense(license): PlayersLicense,
    Json(body): Json<AskPlayers>,
) -> ApiResult<Json<Players>> {
    require_lease(&state, license.server_id, body.instance_id).await?;
    if body.accounts.is_empty() || body.accounts.len() > PLAYERS_MAX {
        return Err(ApiError::bad(
            "invalid_accounts",
            format!("ask about 1 to {PLAYERS_MAX} accounts at once"),
        ));
    }
    let rows = store::players(&state.db, license.server_id, &body.accounts).await?;
    let player = |row: PlayerRow| Player {
        account: row.id,
        username: row.username,
        nickname: row.nickname,
        picture: row.avatar_path.map(|path| state.config.api_link(&path)),
    };
    Ok(Json(Players {
        players: rows.into_iter().map(player).collect(),
    }))
}

/// The fields asked for, each once, in [`FIELDS`] order; an unknown one is refused.
pub(super) fn fields(asked: &[String]) -> ApiResult<Vec<&'static str>> {
    if asked.is_empty() || asked.len() > MAX_ASKED {
        return Err(ApiError::bad(
            "invalid_field",
            "ask for email, about or both",
        ));
    }
    for field in asked {
        if !FIELDS.contains(&field.as_str()) {
            return Err(ApiError::bad(
                "invalid_field",
                "the fields are email and about",
            ));
        }
    }
    Ok(FIELDS
        .into_iter()
        .filter(|field| asked.iter().any(|asked_field| asked_field == field))
        .collect())
}

async fn person(state: &AppState, user: Uuid) -> ApiResult<Person> {
    store::person(&state.db, user)
        .await?
        .ok_or(ApiError::NotFound)
}

/// The answer for `fields`: the shared ones' values, and the rest refused. A shared field the
/// player left empty is `""` (nothing about themselves).
fn evaluate(
    fields: &[&str],
    decided: &BTreeMap<String, String>,
    person: &Person,
) -> (Map<String, Value>, Vec<&'static str>) {
    let mut profile = Map::new();
    let mut refused = Vec::new();
    for field in FIELDS.into_iter().filter(|field| fields.contains(field)) {
        let value = match field {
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

/// The player's answer now for `fields` on `server`.
async fn answer_for(
    state: &AppState,
    user: Uuid,
    server: Uuid,
    fields: &[&str],
) -> ApiResult<(
    Map<String, Value>,
    Vec<&'static str>,
    Person,
    BTreeMap<String, String>,
)> {
    let person = person(state, user).await?;
    let decided = store::decisions(&state.db, user, server).await?;
    let (profile, refused) = evaluate(fields, &decided, &person);
    Ok((profile, refused, person, decided))
}

/// Undecided, or refused and not asked yet this session. Never "never", never twice in a
/// session, and not an email that could not be shared anyway.
fn to_ask(
    refused: &[&'static str],
    decided: &BTreeMap<String, String>,
    asked: &[String],
    person: &Person,
) -> Vec<&'static str> {
    refused
        .iter()
        .copied()
        .filter(|field| {
            matches!(
                decided.get(*field).map(String::as_str),
                None | Some("refused")
            ) && !asked.iter().any(|asked_field| asked_field == field)
                && (*field != "email" || person.email_verified)
        })
        .collect()
}

pub async fn ask(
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
    let server = license.server_id;
    let Some((session, asked)) = store::current_session(&state.db, account, server).await? else {
        return Err(ApiError::refused(
            "not_on_server",
            "this player is not on this server",
        ));
    };
    let (profile, refused, person, decided) = answer_for(&state, account, server, &wanted).await?;
    let to_ask = match body.prompt {
        true => to_ask(&refused, &decided, &asked, &person),
        false => Vec::new(),
    };
    let mut request = None;
    if !to_ask.is_empty() && store::mark_asked(&state.db, session, &to_ask).await? {
        let id = Uuid::now_v7();
        let new = store::NewRequest {
            id,
            session,
            user: account,
            server,
            fields: &wanted,
            ask: &to_ask,
            seconds: ASK_SECONDS,
        };
        store::insert_request(&state.db, new).await?;
        request = Some(Pending {
            id,
            fields: to_ask,
            expires_in: ASK_SECONDS,
        });
    }
    Ok(Json(Asked {
        profile,
        refused,
        request,
    }))
}

pub async fn poll(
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
    let rows = store::requests(&state.db, license.server_id, &body.ids).await?;
    let mut requests = Vec::with_capacity(rows.len());
    for (id, user, asked, pending) in rows {
        if pending {
            let status = "pending";
            requests.push(Polled {
                id,
                status,
                profile: None,
                refused: None,
            });
            continue;
        }
        let wanted: Vec<&str> = FIELDS
            .into_iter()
            .filter(|field| asked.iter().any(|asked_field| asked_field == field))
            .collect();
        let (profile, refused, _, _) = answer_for(&state, user, license.server_id, &wanted).await?;
        requests.push(Polled {
            id,
            status: "done",
            profile: Some(profile),
            refused: Some(refused),
        });
    }
    Ok(Json(PollAnswer { requests }))
}
