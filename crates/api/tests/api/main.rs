// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! End-to-end tests of the API against a real PostgreSQL (downloaded and started by
//! `postgresql_embedded`), one fresh database per scenario. Requests go through the full router
//! (middleware included) without a network socket.

#![allow(clippy::unwrap_used)]

mod accounts;
mod assets;
mod avatars;
mod catalog;
mod csrf;
mod docs_mcp;
mod downloads;
mod friends;
mod housekeeping;
mod launcher_bench;
mod messages;
mod probe;
mod profile_sharing;
mod quiet_writes;
mod reset;
mod server_keys;
mod server_pages;
mod servers;
mod support;
mod support_admin;
mod telemetry;

use accounts::*;
use assets::*;
use avatars::*;
use catalog::*;
use csrf::*;
use docs_mcp::*;
use downloads::*;
use friends::*;
use housekeeping::*;
use launcher_bench::*;
use messages::*;
use probe::*;
use profile_sharing::*;
use quiet_writes::*;
use reset::*;
use server_keys::*;
use server_pages::*;
use servers::*;
use support::*;
use support_admin::*;
use telemetry::*;

#[tokio::test(flavor = "multi_thread")]
async fn api() {
    let settings = postgresql_embedded::Settings {
        timeout: Some(std::time::Duration::from_secs(300)),
        ..Default::default()
    };
    let mut pg = PostgreSQL::new(settings);
    pg.setup().await.unwrap();
    pg.start().await.unwrap();
    // The docs the MCP server and the catalog search answer from, read from the checkout
    // (served, they come from the docs site).
    let dir = docs_checkout();
    let docs = tokio::task::spawn_blocking(move || {
        romevi_portal_api::features::docs::Docs::read_dir(&dir)
    })
    .await
    .unwrap()
    .expect("romevi-docs checked out beside romevi-portal, or PORTAL_DOCS_DIR");
    let _ = DOCS.set(Arc::new(docs));

    accounts(&env(&pg, "accounts").await).await;
    email_and_password_reset(&env(&pg, "reset").await).await;
    cross_site_requests_are_refused(&env(&pg, "csrf").await).await;
    docs_mcp_is_public(&env(&pg, "mcp").await).await;
    catalog_search(&env(&pg, "catalog").await).await;
    servers_and_licenses(&env(&pg, "servers").await).await;
    probe_claims(&pg).await;
    server_keys(&env(&pg, "keys").await).await;
    assets_reach_only_their_servers(&env(&pg, "assets").await).await;
    support_and_admin(&env(&pg, "support").await).await;
    downloads(&env(&pg, "downloads").await).await;
    launcher_and_bench(&env(&pg, "bench").await).await;
    avatars(&env(&pg, "avatars").await).await;
    server_pages(&env(&pg, "pages").await).await;
    friends_and_reports(&env(&pg, "friends").await).await;
    telemetry(&env(&pg, "telemetry").await).await;
    profile_sharing(&env(&pg, "profile_sharing").await).await;
    telemetry_unreachable(&env(&pg, "telemetry_down").await).await;
    telemetry_disabled(&env_adjusted(&pg, "telemetry_off", None, |c| c.telemetry = None).await)
        .await;
    housekeeping(&env(&pg, "housekeeping").await).await;
    let quiet = env(&pg, "quiet").await;
    sessions_are_touched_once(&quiet).await;
    the_friends_list_reads_once(&quiet).await;
    heartbeats_write_presence_when_it_changes(&quiet).await;
    let (stream, calls) = fake_stream().await;
    profiles_and_messages(&env_with(&pg, "messages", Some(stream)).await, &calls).await;

    pg.stop().await.unwrap();
}
