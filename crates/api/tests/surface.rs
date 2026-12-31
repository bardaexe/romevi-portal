// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The API's surface: every endpoint that launchers, game servers, the game, release tooling,
//! the docs site and the website call is still routed. A lost or moved route breaks installed
//! launchers and running servers, so this is the list of paths that must not move.
//!
//! Each request goes through the whole router without credentials (with the CSRF header, or the
//! CSRF layer would answer first). A marker layer on every route tells a routed request (any
//! answer, even 401 or a handler's own 404) from one no route took; a known path must be routed
//! and its method allowed (no 405), and made-up paths must not be routed.

#![allow(clippy::unwrap_used)]

use axum::body::Body;
use axum::http::{HeaderValue, Method, Request, StatusCode};
use axum::response::Response;
use postgresql_embedded::PostgreSQL;
use romevi_portal_api::platform::config::Config;
use romevi_portal_api::platform::mail::Mailer;
use romevi_portal_api::state::AppState;
use tower::ServiceExt;

const ID: &str = "00000000-0000-0000-0000-000000000001";
const ROUTED: &str = "x-test-routed";

/// A free port on the loopback for the tests' PostgreSQL. Left at 0, `postgresql_embedded` finds
/// one by listening on every address, which makes a desktop firewall ask for permission again
/// for every new build of the tests.
fn free_loopback_port() -> u16 {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.local_addr().unwrap().port()
}

/// `(method, path)`; `{id}` stands for a made-up id.
const SURFACE: &[(&str, &str)] = &[
    // Outside /api/v1.
    ("GET", "/api/health"),
    ("GET", "/.well-known/oauth-authorization-server"),
    ("POST", "/mcp"),
    // Accounts.
    ("POST", "/api/v1/auth/register"),
    ("POST", "/api/v1/auth/login"),
    ("POST", "/api/v1/auth/logout"),
    ("GET", "/api/v1/auth/me"),
    ("GET", "/api/v1/auth/availability"),
    ("POST", "/api/v1/auth/email/verify"),
    ("POST", "/api/v1/auth/email/resend"),
    ("POST", "/api/v1/auth/password/forgot"),
    ("POST", "/api/v1/auth/password/reset"),
    ("PATCH", "/api/v1/account/profile"),
    ("PUT", "/api/v1/account/privacy"),
    ("POST", "/api/v1/account/avatar"),
    ("DELETE", "/api/v1/account/avatar"),
    ("POST", "/api/v1/account/email"),
    ("POST", "/api/v1/account/password"),
    ("POST", "/api/v1/account/confirm"),
    ("GET", "/api/v1/account/sessions"),
    ("DELETE", "/api/v1/account/sessions/{id}"),
    ("DELETE", "/api/v1/account/sessions/others"),
    ("DELETE", "/api/v1/account"),
    ("GET", "/api/v1/account/profile-shares"),
    ("PUT", "/api/v1/account/profile-shares/{id}"),
    ("POST", "/api/v1/account/profile-shares/{id}/ask-again"),
    ("GET", "/api/v1/account/standing"),
    ("POST", "/api/v1/account/appeals"),
    ("GET", "/api/v1/account/appeals/{id}"),
    // Servers (owners).
    ("GET", "/api/v1/servers"),
    ("POST", "/api/v1/servers"),
    ("GET", "/api/v1/servers/{id}"),
    ("PATCH", "/api/v1/servers/{id}"),
    ("DELETE", "/api/v1/servers/{id}"),
    ("POST", "/api/v1/servers/{id}/license"),
    ("POST", "/api/v1/servers/{id}/pictures/icon"),
    ("DELETE", "/api/v1/servers/{id}/pictures/icon"),
    // The server panel.
    ("GET", "/api/v1/servers/shared"),
    ("GET", "/api/v1/servers/{id}/panel"),
    ("POST", "/api/v1/servers/{id}/panel/orders"),
    ("GET", "/api/v1/servers/{id}/panel/people"),
    ("POST", "/api/v1/servers/{id}/panel/people"),
    ("PUT", "/api/v1/servers/{id}/panel/people/{id}"),
    ("DELETE", "/api/v1/servers/{id}/panel/people/{id}"),
    ("GET", "/api/v1/servers/{id}/panel/log"),
    ("GET", "/api/v1/servers/{id}/panel/figures"),
    ("DELETE", "/api/v1/servers/{id}/panel/figures"),
    ("POST", "/api/v1/servers/{id}/pictures/banner"),
    ("DELETE", "/api/v1/servers/{id}/pictures/banner"),
    // Public.
    ("GET", "/api/v1/mods/blocked"),
    ("GET", "/api/v1/mods/vicemods"),
    ("PUT", "/api/v1/mods/vicemods"),
    ("GET", "/api/v1/mods/sign-in"),
    ("PUT", "/api/v1/mods/sign-in"),
    ("DELETE", "/api/v1/mods/sign-in"),
    ("POST", "/api/v1/launcher/mod-reports"),
    ("POST", "/api/v1/mods/reports"),
    ("GET", "/api/v1/mods/reports/staff"),
    ("POST", "/api/v1/mods/reports/{id}/close"),
    ("GET", "/api/v1/mods/blocks"),
    ("POST", "/api/v1/mods/blocks"),
    ("POST", "/api/v1/mods/blocks/{id}/lift"),
    ("GET", "/api/v1/public/servers"),
    ("GET", "/api/v1/public/servers/{id}"),
    ("GET", "/api/v1/public/servers/{id}/page"),
    (
        "GET",
        "/api/v1/public/servers/{id}/pictures/icon/0123456789abcdef",
    ),
    ("GET", "/api/v1/public/stats"),
    ("GET", "/api/v1/public/address"),
    ("GET", "/api/v1/public/avatars/{id}/0123456789abcdef"),
    // Friends, profiles, messages, reports.
    ("GET", "/api/v1/friends"),
    ("POST", "/api/v1/friends/requests"),
    ("DELETE", "/api/v1/friends/{id}"),
    ("POST", "/api/v1/friends/{id}/accept"),
    ("PUT", "/api/v1/friends/{id}/block"),
    ("DELETE", "/api/v1/friends/{id}/block"),
    ("GET", "/api/v1/users/someone"),
    ("GET", "/api/v1/chat/token"),
    ("POST", "/api/v1/chat/direct"),
    ("POST", "/api/v1/chat/groups"),
    ("PATCH", "/api/v1/chat/groups/{id}"),
    ("DELETE", "/api/v1/chat/groups/{id}"),
    ("POST", "/api/v1/chat/groups/{id}/members"),
    ("DELETE", "/api/v1/chat/groups/{id}/members/{id}"),
    ("GET", "/api/v1/chat/conversations/{id}"),
    ("POST", "/api/v1/chat/conversations/{id}/messages"),
    ("POST", "/api/v1/chat/conversations/{id}/read"),
    ("POST", "/api/v1/reports"),
    ("GET", "/api/v1/reports/staff"),
    ("POST", "/api/v1/reports/{id}/close"),
    // Game servers.
    ("POST", "/api/v1/game/session"),
    ("POST", "/api/v1/game/heartbeat"),
    ("POST", "/api/v1/game/release"),
    ("GET", "/api/v1/game/assets"),
    ("GET", "/api/v1/game/assets/{id}/package"),
    ("POST", "/api/v1/game/players"),
    ("POST", "/api/v1/game/profiles"),
    ("POST", "/api/v1/game/profiles/poll"),
    ("GET", "/api/v1/game/punches"),
    ("POST", "/api/v1/game/panel/link"),
    ("POST", "/api/v1/game/panel/answers"),
    ("POST", "/api/v1/game/panel/figures"),
    ("GET", "/api/v1/game/guard/sessions"),
    ("POST", "/api/v1/game/guard/flags"),
    ("GET", "/api/v1/game/guard/bans"),
    ("POST", "/api/v1/game/guard/bans"),
    ("DELETE", "/api/v1/game/guard/bans/{id}"),
    // Assets.
    ("GET", "/api/v1/assets"),
    ("POST", "/api/v1/assets"),
    ("GET", "/api/v1/assets/{id}"),
    ("PATCH", "/api/v1/assets/{id}"),
    ("DELETE", "/api/v1/assets/{id}"),
    ("POST", "/api/v1/assets/{id}/versions"),
    ("PATCH", "/api/v1/assets/{id}/versions/{id}"),
    ("PUT", "/api/v1/assets/{id}/servers"),
    // OAuth.
    ("GET", "/api/v1/oauth/authorize"),
    ("POST", "/api/v1/oauth/authorize"),
    ("POST", "/api/v1/oauth/token"),
    ("POST", "/api/v1/oauth/revoke"),
    ("GET", "/api/v1/oauth/metadata"),
    ("GET", "/api/v1/oauth/jwks"),
    // Launcher.
    ("GET", "/api/v1/launcher/me"),
    ("GET", "/api/v1/launcher/signins"),
    ("DELETE", "/api/v1/launcher/signins/{id}"),
    ("GET", "/api/v1/account/launchers"),
    ("DELETE", "/api/v1/account/launchers/{id}"),
    ("POST", "/api/v1/launcher/join"),
    ("POST", "/api/v1/launcher/reports"),
    ("POST", "/api/v1/launcher/punches"),
    ("POST", "/api/v1/launcher/guard/session"),
    ("POST", "/api/v1/launcher/guard/reports"),
    ("GET", "/api/v1/launcher/guard/program"),
    ("GET", "/api/v1/launcher/guard/program/file"),
    ("POST", "/api/v1/launcher/telemetry"),
    ("GET", "/api/v1/launcher/profile-requests/{id}"),
    ("POST", "/api/v1/launcher/profile-requests/{id}"),
    ("GET", "/api/v1/launcher/friends"),
    ("POST", "/api/v1/launcher/friends/requests"),
    ("DELETE", "/api/v1/launcher/friends/{id}"),
    ("POST", "/api/v1/launcher/friends/{id}/accept"),
    ("PUT", "/api/v1/launcher/friends/{id}/block"),
    ("DELETE", "/api/v1/launcher/friends/{id}/block"),
    ("GET", "/api/v1/launcher/chat/token"),
    ("POST", "/api/v1/launcher/chat/direct"),
    ("POST", "/api/v1/launcher/chat/groups"),
    ("PATCH", "/api/v1/launcher/chat/groups/{id}"),
    ("DELETE", "/api/v1/launcher/chat/groups/{id}"),
    ("POST", "/api/v1/launcher/chat/groups/{id}/members"),
    ("DELETE", "/api/v1/launcher/chat/groups/{id}/members/{id}"),
    ("GET", "/api/v1/launcher/chat/events"),
    ("GET", "/api/v1/launcher/chat/conversations"),
    ("GET", "/api/v1/launcher/chat/conversations/{id}"),
    ("POST", "/api/v1/launcher/chat/conversations/{id}/messages"),
    ("POST", "/api/v1/launcher/chat/conversations/{id}/read"),
    ("GET", "/api/v1/launcher/support/tickets"),
    ("GET", "/api/v1/launcher/support/tickets/{id}"),
    ("POST", "/api/v1/launcher/support/tickets"),
    ("POST", "/api/v1/launcher/support/tickets/{id}/messages"),
    ("POST", "/api/v1/launcher/support/tickets/{id}/close"),
    ("GET", "/api/v1/launcher/users/someone"),
    ("POST", "/api/v1/launcher/player-reports"),
    // The game's telemetry.
    ("POST", "/api/v1/telemetry/batches"),
    // Benchmarks.
    ("POST", "/api/v1/bench"),
    ("GET", "/api/v1/bench/aggregate"),
    ("GET", "/api/v1/bench/schema"),
    ("GET", "/api/v1/bench/mine"),
    ("DELETE", "/api/v1/bench/mine"),
    ("PUT", "/api/v1/bench/exclusions/{id}"),
    ("DELETE", "/api/v1/bench/exclusions/{id}"),
    // Quotas, downloads, releases.
    ("GET", "/api/v1/quotas"),
    ("GET", "/api/v1/downloads"),
    ("GET", "/api/v1/downloads/history"),
    ("GET", "/api/v1/downloads/{id}"),
    ("GET", "/api/v1/downloads/{id}/file"),
    ("GET", "/api/v1/downloads/{id}/manifest"),
    ("GET", "/api/v1/downloads/keys"),
    ("GET", "/api/v1/releases"),
    ("POST", "/api/v1/releases"),
    ("POST", "/api/v1/releases/uploads"),
    ("POST", "/api/v1/releases/notes"),
    ("PATCH", "/api/v1/releases/{id}"),
    ("DELETE", "/api/v1/releases/{id}"),
    // Support and admin.
    ("GET", "/api/v1/support/tickets"),
    ("POST", "/api/v1/support/tickets"),
    ("GET", "/api/v1/support/tickets/{id}"),
    ("POST", "/api/v1/support/tickets/{id}/messages"),
    ("POST", "/api/v1/support/tickets/{id}/close"),
    ("GET", "/api/v1/support/staff/tickets"),
    ("GET", "/api/v1/admin/users"),
    ("PATCH", "/api/v1/admin/users/{id}"),
    ("GET", "/api/v1/admin/guard/status"),
    ("GET", "/api/v1/admin/guard/collecting"),
    ("POST", "/api/v1/admin/guard/collecting"),
    ("GET", "/api/v1/admin/guard/test-joins"),
    ("POST", "/api/v1/admin/guard/names"),
    ("GET", "/api/v1/admin/guard/reviewers"),
    ("PUT", "/api/v1/admin/guard/reviewers/{id}"),
    ("GET", "/api/v1/admin/guard/accounts/{id}/standing"),
    ("GET", "/api/v1/admin/guard/cases"),
    ("GET", "/api/v1/admin/guard/cases/{id}"),
    ("POST", "/api/v1/admin/guard/cases/{id}/approve"),
    ("POST", "/api/v1/admin/guard/cases/{id}/reject"),
    ("GET", "/api/v1/admin/guard/appeals"),
    ("POST", "/api/v1/admin/guard/appeals/{id}/decide"),
    ("POST", "/api/v1/admin/guard/appeals/{id}/prepare"),
    ("POST", "/api/v1/admin/guard/appeals/{id}/confirm"),
    ("GET", "/api/v1/admin/guard/bans/{id}"),
    ("POST", "/api/v1/admin/guard/bans/{id}/lift"),
    ("POST", "/api/v1/admin/guard/bans/{id}/split"),
    ("GET", "/api/v1/admin/guard/pending"),
    ("GET", "/api/v1/admin/guard/waves"),
    ("POST", "/api/v1/admin/guard/waves"),
    ("POST", "/api/v1/admin/guard/waves/{id}/confirm"),
    ("POST", "/api/v1/admin/guard/waves/{id}/stop"),
    ("GET", "/api/v1/admin/guard/accounts/{id}/stored"),
    ("GET", "/api/v1/admin/guard/lists"),
    ("POST", "/api/v1/admin/guard/lists/{id}"),
    ("POST", "/api/v1/admin/guard/lists/{id}/{id}/remove"),
    ("GET", "/api/v1/admin/guard/stats"),
    // The docs site's catalog search.
    ("GET", "/api/v1/catalog/vehicles"),
];

/// Paths no route takes.
const MADE_UP: &[(&str, &str)] = &[
    ("GET", "/api/v1/nothing-here"),
    ("GET", "/api/v1/servers/{id}/a/b/c"),
    ("POST", "/api/v1/launcher/does-not-exist"),
];

/// The router as served, with a marker on every routed answer (fallbacks get none).
async fn app(postgres: &PostgreSQL) -> axum::Router {
    postgres.create_database("surface").await.unwrap();
    let mut config = Config::for_tests(postgres.settings().url("surface"));
    config.client_ip_header = Some("x-real-ip".into());
    let db = sqlx::PgPool::connect(&config.database_url).await.unwrap();
    romevi_portal_api::MIGRATOR.run(&db).await.unwrap();
    let state = AppState::with(config, db, Mailer::Memory(Default::default()))
        .await
        .unwrap();
    romevi_portal_api::router(state).route_layer(axum::middleware::map_response(
        |mut response: Response| async move {
            response
                .headers_mut()
                .insert(ROUTED, HeaderValue::from_static("1"));
            response
        },
    ))
}

/// Status and whether a route took the request. Each request has its own address, so the
/// per-address limit never answers first.
async fn send(app: &axum::Router, number: usize, method: &str, path: &str) -> (StatusCode, bool) {
    let request = Request::builder()
        .method(Method::from_bytes(method.as_bytes()).unwrap())
        .uri(path.replace("{id}", ID))
        .header(
            "x-real-ip",
            format!("10.9.{}.{}", number / 250, number % 250 + 1),
        )
        .header("x-romevi-csrf", "1")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    (response.status(), response.headers().contains_key(ROUTED))
}

#[tokio::test(flavor = "multi_thread")]
async fn every_endpoint_is_routed() {
    let settings = postgresql_embedded::Settings {
        timeout: Some(std::time::Duration::from_secs(300)),
        port: free_loopback_port(),
        ..Default::default()
    };
    let mut postgres = PostgreSQL::new(settings);
    postgres.setup().await.unwrap();
    postgres.start().await.unwrap();
    let app = app(&postgres).await;

    let mut lost = Vec::new();
    for (number, (method, path)) in SURFACE.iter().enumerate() {
        let (status, routed) = send(&app, number, method, path).await;
        if !routed || status == StatusCode::METHOD_NOT_ALLOWED {
            lost.push(format!("{method} {path}: {status}, routed: {routed}"));
        }
    }
    for (number, (method, path)) in MADE_UP.iter().enumerate() {
        let (status, routed) = send(&app, SURFACE.len() + number, method, path).await;
        if routed || status != StatusCode::NOT_FOUND {
            lost.push(format!(
                "{method} {path} (made up): {status}, routed: {routed}"
            ));
        }
    }
    postgres.stop().await.unwrap();
    assert!(
        lost.is_empty(),
        "endpoints not as expected:\n{}",
        lost.join("\n")
    );
}
