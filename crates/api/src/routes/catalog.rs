//! The game catalog's search: `GET /api/v1/catalog/{kind}`, public, no sign-in.
//!
//! The docs site browses a kind from static page files; a query or a filter comes here and is
//! answered over the whole kind, a page at a time, in the same row form as those files. The data
//! is embedded at build time (`mcp::catalog`), so an answer only changes with a deploy: it is
//! cached for an hour and carries an `ETag` made from the content's commit and copy time.
//! Requests are limited per address by `limits.catalog`, sized for a page and the five pages
//! the site loads ahead, several times a second.

use std::sync::LazyLock;

use axum::extract::{Path, RawQuery, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits;
use crate::mcp::catalog::{Catalog, Filter, LONGEST, MOST_PAGE};
use crate::mcp::docs::DOCS;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().route("/{kind}", get(search))
}

/// The pages a search may go to: far past any kind's end.
const MOST_PAGES: usize = 1_000_000;

/// The content's version: changes with every sync of the docs, and so with every deploy that
/// brings a new catalog.
static ETAG: LazyLock<HeaderValue> = LazyLock::new(|| {
    let mut hash = Sha256::new();
    hash.update(DOCS.commit.as_deref().unwrap_or_default());
    hash.update([0]);
    hash.update(DOCS.synced_at.as_deref().unwrap_or_default());
    let tag = format!("\"catalog-{}\"", &hex::encode(hash.finalize())[..16]);
    HeaderValue::from_str(&tag).unwrap_or_else(|_| HeaderValue::from_static("\"catalog\""))
});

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
    let mut out = Params {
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
            .filter(|n| (1..=most).contains(n))
            .ok_or_else(|| {
                ApiError::bad(
                    "bad_parameter",
                    format!("{key} must be a whole number from 1 to {most}"),
                )
            })
    };
    for (key, value) in url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()) {
        match key.as_ref() {
            "q" => out.q = text("q", &value)?,
            "class" => out.class = Some(text("class", &value)?).filter(|v| !v.is_empty()),
            "character" => {
                out.character = Some(text("character", &value)?).filter(|v| !v.is_empty());
            }
            "pictures" => {
                out.pictures = match value.as_ref() {
                    "1" | "true" => true,
                    "" | "0" | "false" => false,
                    _ => {
                        return Err(ApiError::bad("bad_parameter", "pictures must be 1 or 0"));
                    }
                };
            }
            "page" => out.page = number("page", &value, MOST_PAGES)?,
            "size" => out.size = Some(number("size", &value, MOST_PAGE)?),
            _ => {}
        }
    }
    Ok(out)
}

/// One page of a search: `{kind, total, page, pages, size, items}`. `None` for no such kind.
pub fn answer(catalog: &Catalog, kind: &str, p: &Params) -> Option<serde_json::Value> {
    let filter = Filter {
        q: &p.q,
        class: p.class.as_deref(),
        character: p.character.as_deref(),
        pictures: p.pictures,
    };
    let found = catalog.find(kind, &filter)?;
    let size = p.size.unwrap_or_else(|| Catalog::page_size(kind));
    let total = found.len();
    Some(json!({
        "kind": kind,
        "total": total,
        "page": p.page,
        "pages": total.div_ceil(size),
        "size": size,
        "items": found.rows((p.page - 1).saturating_mul(size), size),
    }))
}

fn fresh(headers: &HeaderMap) -> bool {
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(str::trim)
        .any(|tag| tag == "*" || tag.trim_start_matches("W/") == ETAG.to_str().unwrap_or_default())
}

async fn search(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Path(kind): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
) -> ApiResult<Response> {
    limits::check(&state.limits.catalog, &ip)?;
    let catalog = DOCS.catalog.as_ref().ok_or(ApiError::NotFound)?;
    let params = parse(query.as_deref())?;
    let cache = [
        (header::CACHE_CONTROL, HeaderValue::from_static(CACHE)),
        (header::ETAG, ETAG.clone()),
    ];
    if !catalog.kind_names().contains(&kind.as_str()) {
        return Err(ApiError::NotFound);
    }
    if fresh(&headers) {
        return Ok((StatusCode::NOT_MODIFIED, cache).into_response());
    }
    let body = answer(catalog, &kind, &params).ok_or(ApiError::NotFound)?;
    Ok((cache, Json(body)).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_are_checked() {
        assert_eq!(
            parse(None).expect("empty"),
            Params {
                page: 1,
                ..Params::default()
            }
        );
        let p = parse(Some(
            "q=ch%C3%A4ir&class=VC_SPORT&character=&pictures=1&page=3&size=100&other=x",
        ))
        .expect("all");
        assert_eq!(
            p,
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
            let e = parse(Some(&bad)).expect_err(&bad);
            assert!(
                matches!(e, ApiError::BadRequest("bad_parameter", _)),
                "{bad}"
            );
        }
    }
}
