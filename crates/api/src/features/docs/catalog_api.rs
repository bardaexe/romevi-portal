// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game catalog's search: `GET /api/v1/catalog/{kind}`, public, no sign-in.
//!
//! The docs site (https://docs.romevi.net) browses a kind from static page files; a query or a
//! filter comes here, from the visitor's browser across origins, and is answered over the whole
//! kind, a page at a time, in the same row form as those files. The data is the docs the API
//! reads from the docs site (`content`), refreshed within minutes of the site publishing
//! new ones: an answer is cached for an hour and carries an `ETag` made from the docs' version,
//! commit and copy time. Every answer, errors included, may be read by any origin
//! (`Access-Control-Allow-Origin: *`; nothing is signed in, and a plain GET needs no preflight).
//! Requests are limited per address by `limits.catalog`, sized for a page and more than the
//! one page the site loads ahead, several times a second.

use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use sha2::{Digest, Sha256};

use super::catalog::{Catalog, Filter, LONGEST, MOST_PAGE};
use super::model::Docs;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits;
use crate::state::AppState;

/// Hex digits of the catalog's hash in its ETag.
const ETAG_DIGITS: usize = 16;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/{kind}", get(search))
        .layer(middleware::map_response(cross_origin))
}

/// Any site may read the answers: the docs site calls this from the browser. Set here, the
/// resource policy wins over the API's `same-origin` (`http::api_headers` keeps a route's).
async fn cross_origin(mut response: Response) -> Response {
    let headers = response.headers_mut();
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    headers.insert(
        "cross-origin-resource-policy",
        HeaderValue::from_static("cross-origin"),
    );
    response
}

/// The pages a search may go to: far past any kind's end.
const MOST_PAGES: usize = 1_000_000;

/// The docs' version: changes whenever the docs site publishes other content.
pub fn etag(docs: &Docs) -> HeaderValue {
    let mut hash = Sha256::new();
    for part in [&docs.version, &docs.commit, &docs.synced_at] {
        hash.update(part.as_deref().unwrap_or_default());
        hash.update([0]);
    }
    let tag = format!(
        "\"catalog-{}\"",
        &hex::encode(hash.finalize())[..ETAG_DIGITS]
    );
    HeaderValue::from_str(&tag).unwrap_or_else(|_| HeaderValue::from_static("\"catalog\""))
}

const CACHE: &str = "public, max-age=3600";

/// The parameters, as given.
#[derive(Debug, Default, PartialEq)]
pub struct Params {
    pub q: String,
    pub class: Option<String>,
    pub character: Option<String>,
    pub pictures: bool,
    pub page: usize,
    pub size: Option<usize>,
}

/// Reads and checks the query string: `q`, `class`, `character` (each at most 64 characters),
/// `pictures` (`1`, `true`, `0`, `false`), `page` (from 1) and `size` (1 to 100).
pub fn parse(query: Option<&str>) -> ApiResult<Params> {
    let mut result = Params {
        page: 1,
        ..Params::default()
    };
    let text = |key: &'static str, value: &str| -> ApiResult<String> {
        if value.chars().count() > LONGEST {
            return Err(ApiError::bad(
                "bad_parameter",
                format!("{key} is longer than {LONGEST} characters"),
            ));
        }
        Ok(value.to_owned())
    };
    let number = |key: &'static str, value: &str, most: usize| -> ApiResult<usize> {
        value
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|size| (1..=most).contains(size))
            .ok_or_else(|| {
                ApiError::bad(
                    "bad_parameter",
                    format!("{key} must be a whole number from 1 to {most}"),
                )
            })
    };
    for (key, value) in url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
        match key.as_ref() {
            "q" => result.q = text("q", &value)?,
            "class" => {
                result.class = Some(text("class", &value)?).filter(|class| !class.is_empty())
            }
            "character" => {
                result.character =
                    Some(text("character", &value)?).filter(|character| !character.is_empty());
            }
            "pictures" => {
                result.pictures = match value.as_ref() {
                    "1" | "true" => true,
                    "" | "0" | "false" => false,
                    _ => {
                        return Err(ApiError::bad("bad_parameter", "pictures must be 1 or 0"));
                    }
                };
            }
            "page" => result.page = number("page", &value, MOST_PAGES)?,
            "size" => result.size = Some(number("size", &value, MOST_PAGE)?),
            _ => {}
        }
    }
    Ok(result)
}

/// One page of a search: `{kind, total, page, pages, size, items}`. `None` for no such kind.
pub fn answer(catalog: &Catalog, kind: &str, params: &Params) -> Option<serde_json::Value> {
    let filter = Filter {
        q: &params.q,
        class: params.class.as_deref(),
        character: params.character.as_deref(),
        pictures: params.pictures,
    };
    let found = catalog.find(kind, &filter)?;
    let size = params.size.unwrap_or_else(|| Catalog::page_size(kind));
    let total = found.len();
    Some(json!({
        "kind": kind,
        "total": total,
        "page": params.page,
        "pages": total.div_ceil(size),
        "size": size,
        "items": found.rows((params.page - 1).saturating_mul(size), size),
    }))
}

fn fresh(headers: &HeaderMap, etag: &HeaderValue) -> bool {
    let etag = etag.to_str().unwrap_or_default();
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(|header| header.split(','))
        .map(str::trim)
        .any(|tag| tag == "*" || tag.trim_start_matches("W/") == etag)
}

async fn search(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(kind): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> ApiResult<Response> {
    limits::check_address(&state.limits.catalog, ip)?;
    let docs = state.docs.current();
    let catalog = docs.catalog.as_ref().ok_or(ApiError::NotFound)?;
    let params = parse(query.as_deref())?;
    let etag = etag(&docs);
    if !catalog.kind_names().contains(&kind.as_str()) {
        return Err(ApiError::NotFound);
    }
    if fresh(&headers, &etag) {
        let cache = [
            (header::CACHE_CONTROL, HeaderValue::from_static(CACHE)),
            (header::ETAG, etag),
        ];
        return Ok((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    let cache = [
        (header::CACHE_CONTROL, HeaderValue::from_static(CACHE)),
        (header::ETAG, etag),
    ];
    let body = answer(catalog, &kind, &params).ok_or(ApiError::NotFound)?;
    Ok((cache, Json(body)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_etag_follows_the_docs() {
        use crate::features::docs::Content;
        let empty = Docs::from_content(&Content::default());
        let first = Docs::from_content(&Content {
            version: Some("0123456789abcdef".to_owned()),
            ..Content::default()
        });
        let second = Docs::from_content(&Content {
            version: Some("fedcba9876543210".to_owned()),
            ..Content::default()
        });
        assert_ne!(etag(&empty), etag(&first));
        assert_ne!(etag(&first), etag(&second));
        assert_eq!(etag(&first), etag(&first));
        let mut headers = HeaderMap::new();
        headers.insert(header::IF_NONE_MATCH, etag(&first));
        assert!(fresh(&headers, &etag(&first)));
        assert!(!fresh(&headers, &etag(&second)));
    }

    #[test]
    fn parameters_are_checked() {
        assert_eq!(
            parse(None).expect("empty"),
            Params {
                page: 1,
                ..Params::default()
            }
        );
        let params = parse(Some(
            "q=ch%C3%A4ir&class=VC_SPORT&character=&pictures=1&page=3&size=100&other=x",
        ))
        .expect("all");
        assert_eq!(
            params,
            Params {
                q: "chäir".to_owned(),
                class: Some("VC_SPORT".to_owned()),
                character: None,
                pictures: true,
                page: 3,
                size: Some(100),
            }
        );
        // An empty query and a one-letter query are queries like any other.
        assert_eq!(parse(Some("q=")).expect("empty q").q, "");
        assert_eq!(parse(Some("q=a")).expect("one letter").q, "a");
        assert!(parse(Some(&format!("q={}", "a".repeat(64)))).is_ok());
        for bad in [
            format!("q={}", "a".repeat(65)),
            format!("class={}", "a".repeat(65)),
            "size=0".to_owned(),
            "size=101".to_owned(),
            "size=-1".to_owned(),
            "size=ten".to_owned(),
            "page=0".to_owned(),
            "page=1.5".to_owned(),
            "page=1000001".to_owned(),
            "pictures=maybe".to_owned(),
        ] {
            let error = parse(Some(&bad)).expect_err(&bad);
            assert!(
                matches!(error, ApiError::BadRequest("bad_parameter", _)),
                "{bad}"
            );
        }
    }
}
