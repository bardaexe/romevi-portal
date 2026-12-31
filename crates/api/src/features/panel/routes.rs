// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the browser calls: the panel's state, its orders, the log and the figures.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use super::model::{Before, Bucket, Days, Give, Logged, Overview, PartState};
use super::relay::{Answer, By, NotSent, Order, Part, Told};
use super::{ANSWERED_WITHIN, kinds, store};
use crate::identity::{Auth, User, confirmed};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// The form of orders and answers this portal speaks.
const FORM: u32 = 1;
/// The outcome of an order the server was given, until it is known.
const GIVEN: &str = "given";
/// The longest code of a refusal, in bytes.
const CODE_MAX: usize = 40;
/// The lines one page of the log has.
const LOG_PAGE: i64 = 50;
/// The days the figures go back, and how many are shown by the hour.
const DAYS_MAX: i32 = 400;
const DAYS_BY_HOUR: i32 = 7;

/// What someone may do on a server.
pub struct Access {
    pub name: String,
    pub owner: bool,
    pub rights: Vec<String>,
}

/// `user`'s access to `server`; 404 when they have nothing to do with it.
pub async fn access(state: &AppState, server: Uuid, user: Uuid) -> ApiResult<Access> {
    let (name, owner, given) = store::access(&state.db, server, user)
        .await?
        .ok_or(ApiError::NotFound)?;
    let rights = match owner {
        true => kinds::RIGHTS.map(str::to_owned).to_vec(),
        false => given,
    };
    Ok(Access {
        name,
        owner,
        rights,
    })
}

impl Access {
    /// Refuses who has not that right here.
    pub fn require(&self, right: &str) -> ApiResult<()> {
        match self.rights.iter().any(|held| held == right) {
            true => Ok(()),
            false => Err(ApiError::refused(
                "right_missing",
                format!("you need the right \"{right}\" on this server"),
            )),
        }
    }
}

pub async fn overview(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Overview>> {
    let access = access(&state, id, user.id).await?;
    let sees = access.rights.iter().any(|right| right == "view");
    let part = |part: Part| {
        state.panel.told(id, part).map(|told: Told| PartState {
            current: told.form == FORM,
            allowed: told.rights,
            statistics: told.statistics,
            state: if sees { told.state } else { Value::Null },
        })
    };
    Ok(Json(Overview {
        id,
        server: part(Part::Server),
        keeper: part(Part::Keeper),
        name: access.name,
        owner: access.owner,
        rights: access.rights,
    }))
}

/// Gives the server an order and waits for what came of it.
pub async fn order(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(give): Json<Give>,
) -> ApiResult<Json<Value>> {
    check(&state.limits.panel_orders, &user.id)?;
    let right = kinds::needed(&give.kind)
        .ok_or_else(|| ApiError::bad("unknown_order", "there is no such order"))?;
    let access = access(&state, id, user.id).await?;
    access.require(right)?;
    // An account nobody confirmed steers no server.
    user.require_trusted()?;
    if kinds::dangerous(&give.kind) {
        confirmed::require(&state.db, &user).await?;
    }
    // Before the server hears of it: a browser that goes away ends this function halfway.
    let line = begin_line(&state, id, &user, &give).await?;
    let outcome = carry(&state, id, &user, access, give).await;
    if let Some(line) = line {
        let came = match &outcome {
            Ok(_) => "done",
            Err(ApiError::Passed(_, code, _, _)) => code.as_str(),
            Err(ApiError::Disabled(code, _)) => *code,
            Err(_) => "failed",
        };
        store::came(&state.db, line, came).await?;
    }
    outcome
}

/// Writes that the order was given, when the log keeps it: the line its outcome goes to.
async fn begin_line(
    state: &AppState,
    server: Uuid,
    user: &User,
    give: &Give,
) -> ApiResult<Option<Uuid>> {
    let target = kinds::target(&give.kind, &give.args);
    let new_download = || {
        let file = (server, user.id, format!("{} {target}", give.kind));
        state.panel_downloads.due(file, ())
    };
    if !kinds::logged(&give.kind, &give.args, new_download) {
        return Ok(None);
    }
    let line = store::Line {
        server,
        user: Some(user.id),
        action: &give.kind,
        target: &target,
        outcome: GIVEN,
    };
    Ok(Some(store::log(&state.db, line).await?))
}

/// Hands the order to the server and waits for its answer. Whoever calls this checked the right.
pub async fn carry(
    state: &AppState,
    server: Uuid,
    user: &User,
    access: Access,
    give: Give,
) -> ApiResult<Json<Value>> {
    let taker = kinds::taker(&give.kind);
    let order = Order {
        id: Uuid::now_v7(),
        kind: give.kind,
        args: give.args,
        by: By {
            account: user.id,
            name: user.username.clone(),
            owner: access.owner,
            rights: access.rights,
        },
    };
    let answered = state
        .panel
        .send(server, taker, order)
        .map_err(|why| match why {
            NotSent::Away => ApiError::Disabled(
                "server_away",
                "the server is not connected to the portal".into(),
            ),
            NotSent::Busy => ApiError::RateLimited,
        })?;
    match tokio::time::timeout(ANSWERED_WITHIN, answered).await {
        Ok(Ok(answer)) => told(answer),
        _ => Err(ApiError::Disabled(
            "no_answer",
            "the server did not answer in time; look whether it was done before you try again"
                .into(),
        )),
    }
}

/// The server's own answer, passed on: what it says no to is a conflict with its code.
fn told(answer: Answer) -> ApiResult<Json<Value>> {
    if answer.ok {
        return Ok(Json(json!({ "result": answer.result })));
    }
    let (code, message) = answer.error.map_or_else(
        || ("failed".to_owned(), "the server refused".to_owned()),
        |why| (word(why.code), why.message),
    );
    Err(ApiError::Passed(StatusCode::CONFLICT, code, message, None))
}

/// A code as the log keeps it: one short word, whatever the server sent.
fn word(code: String) -> String {
    let plain = !code.is_empty()
        && code.len() <= CODE_MAX
        && code
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    if plain { code } else { "failed".to_owned() }
}

pub async fn log(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<Before>,
) -> ApiResult<Json<Vec<Logged>>> {
    // Everyone with a right here may see what the others did.
    access(&state, id, user.id).await?;
    let lines = store::logged(&state.db, id, query.before, LOG_PAGE).await?;
    Ok(Json(lines))
}

pub async fn figures(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Query(query): Query<Days>,
) -> ApiResult<Json<Vec<Bucket>>> {
    access(&state, id, user.id).await?.require("view")?;
    let days = query.days.unwrap_or(1).clamp(1, DAYS_MAX);
    let unit = if days <= DAYS_BY_HOUR { "hour" } else { "day" };
    Ok(Json(store::figures(&state.db, id, days, unit).await?))
}

/// The owner deletes what was counted.
pub async fn forget_figures(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if !access(&state, id, user.id).await?.owner {
        return Err(ApiError::Forbidden("only the owner deletes the statistics"));
    }
    store::forget_figures(&state.db, id).await?;
    log_done(&state, id, Some(user.id), "figures.forget", "").await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Writes down something done here, by `user` or by the server's own console.
pub async fn log_done(
    state: &AppState,
    server: Uuid,
    user: Option<Uuid>,
    action: &str,
    target: &str,
) -> ApiResult<()> {
    let line = store::Line {
        server,
        user,
        action,
        target,
        outcome: "done",
    };
    store::log(&state.db, line).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_servers_code_is_one_short_word() {
        assert_eq!(word("not_allowed".into()), "not_allowed");
        for wrong in ["", "Done <b>", "a b", &"x".repeat(CODE_MAX + 1)] {
            assert_eq!(word(wrong.to_owned()), "failed", "{wrong}");
        }
    }
}
