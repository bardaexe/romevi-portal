// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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

/// Servers in one page of the list when the page size is not given.
const DEFAULT_LIMIT: usize = 100;
/// The most servers in one page of the list.
const MOST_LIMIT: usize = 500;

/// The website's CDN answers for everyone from one copy for 15 seconds, and for 15 more while it
/// fetches the next: what is shown is at most half a minute old, a server's own heartbeat.
const CACHED: HeaderValue =
    HeaderValue::from_static("public, max-age=5, s-maxage=15, stale-while-revalidate=15");

fn cached(mut response: Response) -> Response {
    response.headers_mut().insert(header::CACHE_CONTROL, CACHED);
    response
}

/// The servers whose name, description or owner holds `needle`, with `tag`.
fn matching(all: &[Listing], query: &ListQuery) -> Vec<Listing> {
    let needle = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_lowercase);
    let tag = query.tag.as_deref().map(str::to_lowercase);
    all.iter()
        .filter(|server| {
            needle.as_ref().is_none_or(|needle| {
                server.name.to_lowercase().contains(needle)
                    || server.description.to_lowercase().contains(needle)
                    || server.owner.to_lowercase().contains(needle)
            })
        })
        .filter(|server| {
            tag.as_ref()
                .is_none_or(|wanted| server.tags.iter().any(|server_tag| server_tag == wanted))
        })
        .cloned()
        .collect()
}

pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let matching = matching(&all, &query);
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MOST_LIMIT);
    let start = query.offset.min(matching.len());
    let end = (start + limit).min(matching.len());
    let page = Page {
        total: matching.len(),
        servers: &matching[start..end],
    };
    Ok(cached(Json(page).into_response()))
}

pub async fn one(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let server = all
        .iter()
        .find(|server| server.id == id)
        .ok_or(ApiError::NotFound)?;
    Ok(cached(Json(server).into_response()))
}

pub async fn page(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let mut page = store::page(&state.db, id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let url = |kind: Kind| {
        page.pictures
            .get(kind.name())
            .and_then(|page| page.get("tag"))
            .and_then(|tag| tag.as_str())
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
    let players = all.iter().map(|server| i64::from(server.players)).sum();
    let stats = Stats {
        servers: all.len(),
        players,
    };
    Ok(cached(Json(stats).into_response()))
}
