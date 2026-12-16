// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The public list's handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::Kind;
use super::model::{ListQuery, Listing, Page, Stats};
use super::store;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::immutable_picture;
use crate::state::AppState;

fn cached(mut response: Response) -> Response {
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=5"),
    );
    response
}

/// The servers whose name, description or owner holds `needle`, with `tag`.
fn matching(all: &[Listing], q: &ListQuery) -> Vec<Listing> {
    let needle =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
    let tag = q.tag.as_deref().map(str::to_lowercase);
    all.iter()
        .filter(|s| {
            needle.as_ref().is_none_or(|n| {
                s.name.to_lowercase().contains(n)
                    || s.description.to_lowercase().contains(n)
                    || s.owner.to_lowercase().contains(n)
            })
        })
        .filter(|s| tag.as_ref().is_none_or(|t| s.tags.iter().any(|x| x == t)))
        .cloned()
        .collect()
}

pub async fn list(
    State(state): State<AppState>,
    Query(q): Query<ListQuery>,
) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let matching = matching(&all, &q);
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let start = q.offset.min(matching.len());
    let end = (start + limit).min(matching.len());
    let page = Page {
        total: matching.len(),
        servers: &matching[start..end],
    };
    Ok(cached(Json(page).into_response()))
}

pub async fn one(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let server = all.iter().find(|s| s.id == id).ok_or(ApiError::NotFound)?;
    Ok(cached(Json(server).into_response()))
}

pub async fn page(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let mut page = store::page(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let url = |kind: Kind| {
        page.pictures
            .get(kind.name())
            .and_then(|p| p.get("tag"))
            .and_then(|t| t.as_str())
            .map(|tag| kind.url(id, tag))
    };
    let (icon, banner) = (url(Kind::Icon), url(Kind::Banner));
    page.icon_url = icon;
    page.banner_url = banner;
    Ok(cached(Json(page).into_response()))
}

/// A server's picture. Its address changes with the picture, so it is cached for a year.
pub async fn picture(
    State(state): State<AppState>,
    Path((id, kind, tag)): Path<(Uuid, String, String)>,
) -> ApiResult<Response> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    if !crate::platform::picture::is_tag(&tag) {
        return Err(ApiError::NotFound);
    }
    let current = store::picture_tag(&state.db, id, kind.name()).await?;
    if current.as_deref() != Some(tag.as_str()) {
        return Err(ApiError::NotFound);
    }
    let bytes = state
        .storage
        .get(&kind.key(id, &tag))
        .await
        .map_err(|_| ApiError::NotFound)?;
    Ok(immutable_picture(kind.shape().content_type(), bytes))
}

pub async fn stats(State(state): State<AppState>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let players = all.iter().map(|s| i64::from(s.players)).sum();
    let stats = Stats {
        servers: all.len(),
        players,
    };
    Ok(cached(Json(stats).into_response()))
}
