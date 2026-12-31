// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! End-to-end tests of the API against a real PostgreSQL (downloaded and started by
//! `postgresql_embedded`), one fresh database per scenario. Requests go through the full router
//! (middleware included) without a network socket.

#![allow(clippy::unwrap_used)]

mod accounts;
mod assets;
mod avatars;
mod catalog;
mod confirmed;
mod csrf;
mod docs_mcp;
mod downloads;
mod friends;
mod guard;
mod guard_program;
mod housekeeping;
mod late_migration;
mod launcher_bench;
mod licenses;
mod live_messages;
mod messages;
mod mod_blocks;
mod probe;
mod profile_sharing;
mod punches;
mod quiet_writes;
mod quotas;
mod relays;
mod release_manifests;
mod reset;
mod retired_channels;
mod server_keys;
mod server_pages;
mod server_panel;
mod server_whitelist;
mod servers;
mod support;
mod support_admin;
mod telemetry;

use accounts::*;
use assets::*;
use avatars::*;
use catalog::*;
use confirmed::*;
use csrf::*;
use docs_mcp::*;
use downloads::*;
use friends::*;
use guard::*;
use guard_program::*;
use housekeeping::*;
use late_migration::*;
use launcher_bench::*;
use licenses::*;
use live_messages::*;
use messages::*;
use mod_blocks::*;
use probe::*;
use profile_sharing::*;
use punches::*;
use quiet_writes::*;
use quotas::*;
use relays::*;
use release_manifests::*;
use reset::*;
use retired_channels::*;
use server_keys::*;
use server_pages::*;
use server_panel::*;
use server_whitelist::*;
use servers::*;
use support::*;
use support_admin::*;
use telemetry::*;

/// The connections the tests' PostgreSQL allows.
const MAX_CONNECTIONS: &str = "400";

/// A free port on the loopback for the tests' PostgreSQL. Left at 0, `postgresql_embedded` finds
/// one by listening on every address, which makes a desktop firewall ask for permission again
/// for every new build of the tests.
fn free_loopback_port() -> u16 {
    let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.local_addr().unwrap().port()
}

#[tokio::test(flavor = "multi_thread")]
async fn api() {
    let mut settings = postgresql_embedded::Settings {
        timeout: Some(std::time::Duration::from_secs(300)),
        port: free_loopback_port(),
        ..Default::default()
    };
    // Every scenario's instances keep their pools and notification connections open until the
    // end: more than PostgreSQL's default 100 connections.
    settings
        .configuration
        .insert("max_connections".into(), MAX_CONNECTIONS.into());
    let mut postgres = PostgreSQL::new(settings);
    postgres.setup().await.unwrap();
    postgres.start().await.unwrap();
    // The docs the MCP server and the catalog search answer from, read from the checkout
    // (served, they come from the docs site).
    let directory = docs_checkout();
    let docs = tokio::task::spawn_blocking(move || {
        romevi_portal_api::features::docs::Docs::read_dir(&directory)
    })
    .await
    .unwrap()
    .expect("romevi-docs checked out beside romevi-portal, or PORTAL_DOCS_DIR");
    let _ = DOCS.set(Arc::new(docs));

    accounts(&env(&postgres, "accounts").await).await;
    names_reach_every_instance(&env(&postgres, "names").await).await;
    email_and_password_reset(&env(&postgres, "reset").await).await;
    old_reset_links_end(&env(&postgres, "reset_links").await).await;
    cross_site_requests_are_refused(&env(&postgres, "csrf").await).await;
    docs_mcp_is_public(&env(&postgres, "mcp").await).await;
    catalog_search(&env(&postgres, "catalog").await).await;
    servers_and_licenses(&env(&postgres, "servers").await).await;
    the_list_follows_changes_without_a_reset(&env(&postgres, "list_follows").await).await;
    probe_claims(&postgres).await;
    server_keys(&env(&postgres, "keys").await).await;
    license_keys_are_kept_and_stop_at_once(&env(&postgres, "licenses").await).await;
    punches_for_listed_servers(&env(&postgres, "punches").await).await;
    punches_cross_instances(&env(&postgres, "punches_two").await).await;
    relayed_servers(&env(&postgres, "relays").await).await;
    assets_reach_only_their_servers(&env(&postgres, "assets").await).await;
    quotas_are_the_same_for_everyone(&env(&postgres, "quotas").await).await;
    support_and_admin(&env(&postgres, "support").await).await;
    downloads(&env(&postgres, "downloads").await).await;
    guard_program(&env(&postgres, "guard_program").await).await;
    release_manifests(
        &env_adjusted(&postgres, "manifests", None, |config| {
            config.release_key = Some(throwaway_release_key())
        })
        .await,
    )
    .await;
    release_manifests_unsigned(&env(&postgres, "manifests_off").await).await;
    blocked_mods(
        &env_adjusted(&postgres, "mod_blocks", None, |config| {
            config.release_key = Some(throwaway_release_key())
        })
        .await,
    )
    .await;
    blocked_mods_unsigned(&env(&postgres, "mod_blocks_off").await).await;
    retired_channels_go(&postgres).await;
    a_late_migration_is_applied(&postgres).await;
    launcher_and_bench(&env(&postgres, "bench").await).await;
    avatars(&env(&postgres, "avatars").await).await;
    server_pages(&env(&postgres, "pages").await).await;
    server_panel(&env(&postgres, "panel").await).await;
    server_whitelist(&env(&postgres, "whitelist").await).await;
    dangerous_actions_need_the_password(&env(&postgres, "confirmed").await).await;
    a_confirmation_ends(&env(&postgres, "confirmed_ends").await).await;
    accounts_without_a_password_prove_nothing(&env(&postgres, "no_password").await).await;
    server_figures(&env(&postgres, "figures").await).await;
    friends_and_reports(&env(&postgres, "friends").await).await;
    telemetry(&env(&postgres, "telemetry").await).await;
    profile_sharing(&env(&postgres, "profile_sharing").await).await;
    launcher_shares(&env(&postgres, "launcher_shares").await).await;
    joined_players(&env(&postgres, "joined_players").await).await;
    telemetry_unreachable(&env(&postgres, "telemetry_down").await).await;
    telemetry_disabled(
        &env_adjusted(&postgres, "telemetry_off", None, |config| {
            config.telemetry = None
        })
        .await,
    )
    .await;
    housekeeping(&env(&postgres, "housekeeping").await).await;
    let quiet = env(&postgres, "quiet").await;
    sessions_are_touched_once(&quiet).await;
    the_friends_list_reads_once(&quiet).await;
    heartbeats_write_presence_when_it_changes(&quiet).await;
    the_lease_is_known_after_a_heartbeat(&quiet).await;
    without_a_guard_service(&env(&postgres, "guard_none").await).await;
    project_test_servers(&env(&postgres, "guard_test").await).await;
    let (service, config) = fake_guard().await;
    let privacy_file = privacy_file().await;
    let guarded = env_adjusted(&postgres, "guard", None, |api| {
        api.guard = Some(config);
        api.privacy_file = privacy_file;
    })
    .await;
    with_a_guard_service(&guarded, &service).await;
    staff_and_the_guard_service(&guarded, &service).await;
    following_the_guard_service(&guarded, &service).await;
    let (stream, calls) = fake_stream().await;
    let messages = env_with(&postgres, "messages", Some(stream)).await;
    profiles_and_messages(&messages, &calls).await;
    live_messages(&messages).await;

    postgres.stop().await.unwrap();
}
