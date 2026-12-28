// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The handlers of the staff's entries and of the reports about mods.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde_json::{Value, json};
use uuid::Uuid;

use super::model::{
    Block, Lift, NewBlock, NewReport, REASONS, Report, ReportsQuery, SignIn, ViceModsSwitch,
};
use super::{names, store};
use crate::identity::{Asker, Auth, User, audit, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

/// The most characters in a mod's name.
const NAME_MAX: usize = 100;
/// The most characters in a reason or a report's details.
const TEXT_MAX: usize = 1000;
/// The most characters in what players and server owners are told.
const WHY_MAX: usize = 200;
/// The most characters in a client id.
const CLIENT_ID_MAX: usize = 200;
/// The most characters in the server a report names.
const SERVER_MAX: usize = 200;

fn require_staff(user: &User) -> ApiResult<()> {
    if user.has_role(role::SUPPORT) {
        Ok(())
    } else {
        Err(ApiError::Forbidden("staff only"))
    }
}

fn known_reason(reason: &str) -> ApiResult<()> {
    if REASONS.contains(&reason) {
        return Ok(());
    }
    Err(ApiError::bad(
        "invalid_reason",
        format!("the reason is one of {}", REASONS.join(", ")),
    ))
}

/// `text` when there is any.
fn given(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

pub async fn report<Who: Asker>(
    State(state): State<AppState>,
    ip: ClientIp,
    who: Who,
    Json(body): Json<NewReport>,
) -> ApiResult<StatusCode> {
    let me = who.user();
    check(&state.limits.reports, &me.id)?;
    known_reason(&body.reason)?;
    let name = validate::shown(&body.name, "invalid_name", 1, NAME_MAX)?;
    let server = validate::text(&body.server, "invalid_server", 0, SERVER_MAX)?;
    let details = validate::text(&body.details, "invalid_details", 0, TEXT_MAX)?;
    let sha256 = given(body.sha256.as_deref())
        .map(names::sha256)
        .transpose()?;
    let page = given(body.page.as_deref()).map(names::page).transpose()?;
    let report = store::NewReport {
        reporter: me.id,
        name: &name,
        sha256: sha256.as_deref(),
        page: page.as_deref(),
        server: &server,
        reason: &body.reason,
        details: &details,
    };
    store::report(&state.db, report).await?;
    let detail = json!({ "name": name, "sha256": sha256, "page": page, "reason": body.reason });
    audit(&state, Some(me.id), Some(ip), "mod.reported", detail).await;
    Ok(StatusCode::ACCEPTED)
}

pub async fn reports(
    State(state): State<AppState>,
    Auth(me): Auth,
    Query(query): Query<ReportsQuery>,
) -> ApiResult<Json<Vec<Report>>> {
    require_staff(&me)?;
    Ok(Json(store::reports(&state.db, query.closed).await?))
}

pub async fn close_report(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    require_staff(&me)?;
    if !store::close_report(&state.db, id, me.id).await? {
        return Err(ApiError::NotFound);
    }
    let detail = json!({ "report_id": id });
    audit(&state, Some(me.id), Some(ip), "mod.report_closed", detail).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn blocks(State(state): State<AppState>, Auth(me): Auth) -> ApiResult<Json<Vec<Block>>> {
    require_staff(&me)?;
    Ok(Json(store::blocks(&state.db).await?))
}

pub async fn block(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Json(body): Json<NewBlock>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    require_staff(&me)?;
    let value = body.kind.value(&body.value)?;
    let name = validate::shown(&body.name, "invalid_name", 1, NAME_MAX)?;
    let why = validate::shown(&body.why, "invalid_why", 1, WHY_MAX)?;
    let reason = validate::text(&body.reason, "invalid_reason", 1, TEXT_MAX)?;
    let new = store::NewBlock {
        kind: body.kind,
        value: &value,
        name: &name,
        why: &why,
        reason: &reason,
        by: me.id,
    };
    let id = store::block(&state.db, new)
        .await?
        .ok_or_else(|| ApiError::conflict("blocked", "that is blocked already"))?;
    state.mod_blocks.invalidate().await;
    let detail = json!({ "block_id": id, "kind": body.kind, "value": value, "name": name, "why": why, "reason": reason });
    audit(&state, Some(me.id), Some(ip), "mod.blocked", detail).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": id }))))
}

pub async fn lift(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Lift>,
) -> ApiResult<StatusCode> {
    require_staff(&me)?;
    let reason = validate::text(&body.reason, "invalid_reason", 1, TEXT_MAX)?;
    if !store::lift(&state.db, id, me.id, &reason).await? {
        return Err(ApiError::NotFound);
    }
    state.mod_blocks.invalidate().await;
    let detail = json!({ "block_id": id, "reason": reason });
    audit(&state, Some(me.id), Some(ip), "mod.unblocked", detail).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Whether Vice Mods is on as a source.
pub async fn vicemods(
    State(state): State<AppState>,
    Auth(me): Auth,
) -> ApiResult<Json<ViceModsSwitch>> {
    me.require_role(role::ADMIN)?;
    let on = store::list(&state.db).await?.vicemods_on;
    Ok(Json(ViceModsSwitch { on }))
}

pub async fn switch_vicemods(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Json(body): Json<ViceModsSwitch>,
) -> ApiResult<StatusCode> {
    me.require_role(role::ADMIN)?;
    store::switch_vicemods(&state.db, body.on).await?;
    state.mod_blocks.invalidate().await;
    let detail = json!({ "on": body.on });
    audit(
        &state,
        Some(me.id),
        Some(ip),
        "mod.vicemods_switched",
        detail,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// How players sign in at Vice Mods; null while they cannot.
pub async fn sign_in(
    State(state): State<AppState>,
    Auth(me): Auth,
) -> ApiResult<Json<Option<SignIn>>> {
    me.require_role(role::ADMIN)?;
    Ok(Json(store::list(&state.db).await?.sign_in()))
}

pub async fn set_sign_in(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Json(body): Json<SignIn>,
) -> ApiResult<StatusCode> {
    me.require_role(role::ADMIN)?;
    let client_id = body.client_id.trim().to_owned();
    let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
    if client_id.is_empty() || client_id.len() > CLIENT_ID_MAX || !client_id.bytes().all(plain) {
        return Err(ApiError::bad(
            "invalid_client_id",
            "a client id is letters, digits, dashes, dots and underscores",
        ));
    }
    let sign_in = SignIn {
        client_id,
        authorize_url: names::sign_in_address(&body.authorize_url)?,
        token_url: names::sign_in_address(&body.token_url)?,
    };
    store::set_sign_in(&state.db, Some(&sign_in)).await?;
    state.mod_blocks.invalidate().await;
    let detail = json!({ "sign_in": sign_in });
    audit(&state, Some(me.id), Some(ip), "mod.sign_in_set", detail).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn clear_sign_in(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
) -> ApiResult<StatusCode> {
    me.require_role(role::ADMIN)?;
    store::set_sign_in(&state.db, None).await?;
    state.mod_blocks.invalidate().await;
    audit(
        &state,
        Some(me.id),
        Some(ip),
        "mod.sign_in_cleared",
        json!({}),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
