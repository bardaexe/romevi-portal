// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Request rate limits, kept in memory per instance (GCRA, from `governor`).
//!
//! With several instances behind a load balancer each enforces its own share, so the effective
//! limit is at most N times this; the limits are sized so that is still safe. Account-level
//! protections that must hold across instances (a single lease per license, unique names) live
//! in the database instead.

use std::hash::Hash;
use std::net::{IpAddr, Ipv6Addr};
use std::num::NonZeroU32;
use std::time::Duration;

use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};

use crate::platform::error::{ApiError, ApiResult};

fn quota(per: Duration, burst: u32) -> Quota {
    Quota::with_period(per)
        .expect("a non-zero period")
        .allow_burst(NonZeroU32::new(burst).expect("a non-zero burst"))
}

/// The bits of an IPv6 address that name its network: a home or a rented machine gets at least a
/// /64 and uses any address in it.
const V6_NETWORK_BITS: u32 = 64;

/// Whom a limit by address counts: an IPv4 address, or an IPv6 address's /64 network.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Network(IpAddr);

impl From<IpAddr> for Network {
    fn from(address: IpAddr) -> Self {
        Self(match address.to_canonical() {
            IpAddr::V6(address) => {
                let host_bits = Ipv6Addr::BITS - V6_NETWORK_BITS;
                Ipv6Addr::from_bits(address.to_bits() >> host_bits << host_bits).into()
            }
            v4 => v4,
        })
    }
}

pub struct Limits {
    /// Every API request, by address.
    pub general: DefaultKeyedRateLimiter<Network>,
    /// Sign in, sign up, password reset, by address.
    pub auth: DefaultKeyedRateLimiter<Network>,
    /// Sign-in attempts against one account, from anywhere: stops a spread-out guessing attack.
    pub login_account: DefaultKeyedRateLimiter<String>,
    /// The sign-up form's "is this name free" check, by address.
    pub availability: DefaultKeyedRateLimiter<Network>,
    /// Emails sent to one address (verification, reset).
    pub email_sends: DefaultKeyedRateLimiter<String>,
    /// Game server API calls, by license.
    pub game: DefaultKeyedRateLimiter<Vec<u8>>,
    /// Asset uploads, by user.
    pub uploads: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Support messages, by user.
    pub support: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Benchmark sessions shared, by user.
    pub bench: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Friend requests, by user: no spamming strangers.
    pub friend_requests: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Reports, by user.
    pub reports: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Messages sent, per person.
    pub messages: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Conversations started and groups changed, per person.
    pub conversations: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// The launcher's conversation reads, per person: each one asks Stream. The launcher reads
    /// its list at start and when it changed, and a conversation when it opens.
    pub inbox: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// OAuth approvals, token exchanges and revocations, by address. Looser than `auth`: codes
    /// and tokens are 256-bit random (nothing to guess), and many launchers behind one address
    /// refresh every hour.
    pub oauth: DefaultKeyedRateLimiter<Network>,
    /// Telemetry batches, by player: one a minute is normal, retries come in bursts.
    pub telemetry: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Profile requests and their polls, by license: a busy server asks for many players at once.
    pub profiles: DefaultKeyedRateLimiter<Vec<u8>>,
    /// Who joined a server, by license: 64 players a request, and a server of 2048 may start full.
    pub players: DefaultKeyedRateLimiter<Vec<u8>>,
    /// Profile prompts read and answered, by player.
    pub profile_answers: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// The docs' MCP server, by address: an assistant calls tools in quick runs, then reads.
    pub mcp: DefaultKeyedRateLimiter<Network>,
    /// The docs' catalog search, by address: a page turn is the page and five loaded ahead, and
    /// a reader may turn several pages a second.
    pub catalog: DefaultKeyedRateLimiter<Network>,
    /// Punches asked, by player: a join asks one or two.
    pub punches: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// Guard sessions and reports, by player: a report every half minute is normal.
    pub guard: DefaultKeyedRateLimiter<uuid::Uuid>,
    /// The panel's link, by license: two requests for each order its people give.
    pub panel_servers: DefaultKeyedRateLimiter<Vec<u8>>,
    /// Orders given in a server's panel, by person: a page asks a few at once, and a backup
    /// comes in many pieces.
    pub panel_orders: DefaultKeyedRateLimiter<uuid::Uuid>,
}

impl Limits {
    pub fn new() -> Self {
        Self {
            general: RateLimiter::keyed(quota(Duration::from_millis(100), 120)),
            auth: RateLimiter::keyed(quota(Duration::from_secs(6), 10)),
            login_account: RateLimiter::keyed(quota(Duration::from_secs(90), 10)),
            availability: RateLimiter::keyed(quota(Duration::from_millis(500), 30)),
            email_sends: RateLimiter::keyed(quota(Duration::from_secs(300), 3)),
            game: RateLimiter::keyed(quota(Duration::from_secs(1), 30)),
            uploads: RateLimiter::keyed(quota(Duration::from_secs(120), 10)),
            support: RateLimiter::keyed(quota(Duration::from_secs(30), 5)),
            bench: RateLimiter::keyed(quota(Duration::from_secs(60), 10)),
            friend_requests: RateLimiter::keyed(quota(Duration::from_secs(30), 20)),
            reports: RateLimiter::keyed(quota(Duration::from_secs(60), 5)),
            messages: RateLimiter::keyed(quota(Duration::from_secs(1), 20)),
            conversations: RateLimiter::keyed(quota(Duration::from_secs(10), 20)),
            inbox: RateLimiter::keyed(quota(Duration::from_secs(2), 30)),
            oauth: RateLimiter::keyed(quota(Duration::from_secs(1), 60)),
            telemetry: RateLimiter::keyed(quota(Duration::from_secs(15), 8)),
            profiles: RateLimiter::keyed(quota(Duration::from_millis(50), 120)),
            players: RateLimiter::keyed(quota(Duration::from_millis(50), 120)),
            profile_answers: RateLimiter::keyed(quota(Duration::from_millis(500), 20)),
            mcp: RateLimiter::keyed(quota(Duration::from_millis(500), 60)),
            catalog: RateLimiter::keyed(quota(Duration::from_millis(50), 60)),
            punches: RateLimiter::keyed(quota(Duration::from_secs(2), 10)),
            guard: RateLimiter::keyed(quota(Duration::from_secs(5), 20)),
            panel_servers: RateLimiter::keyed(quota(Duration::from_millis(50), 240)),
            panel_orders: RateLimiter::keyed(quota(Duration::from_millis(100), 120)),
        }
    }

    /// Forgets keys that are back to a full allowance, so memory tracks active clients only.
    pub fn shrink(&self) {
        self.general.retain_recent();
        self.auth.retain_recent();
        self.login_account.retain_recent();
        self.availability.retain_recent();
        self.email_sends.retain_recent();
        self.game.retain_recent();
        self.uploads.retain_recent();
        self.support.retain_recent();
        self.bench.retain_recent();
        self.friend_requests.retain_recent();
        self.reports.retain_recent();
        self.messages.retain_recent();
        self.conversations.retain_recent();
        self.inbox.retain_recent();
        self.oauth.retain_recent();
        self.telemetry.retain_recent();
        self.profiles.retain_recent();
        self.players.retain_recent();
        self.profile_answers.retain_recent();
        self.mcp.retain_recent();
        self.catalog.retain_recent();
        self.punches.retain_recent();
        self.guard.retain_recent();
        self.panel_servers.retain_recent();
        self.panel_orders.retain_recent();
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

pub fn check<K: Hash + Eq + Clone>(limiter: &DefaultKeyedRateLimiter<K>, key: &K) -> ApiResult<()> {
    limiter.check_key(key).map_err(|_| ApiError::RateLimited)
}

/// [`check`] for a limit by address.
pub fn check_address(limiter: &DefaultKeyedRateLimiter<Network>, address: IpAddr) -> ApiResult<()> {
    check(limiter, &address.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(address: &str) -> Network {
        address.parse::<IpAddr>().unwrap().into()
    }

    #[test]
    fn an_ipv6_network_counts_as_one_and_an_ipv4_address_alone() {
        assert_eq!(network("2001:db8:1:2::1"), network("2001:db8:1:2:ffff::9"));
        assert_ne!(network("2001:db8:1:2::1"), network("2001:db8:1:3::1"));
        assert_ne!(network("192.0.2.1"), network("192.0.2.2"));
        assert_eq!(network("::ffff:192.0.2.1"), network("192.0.2.1"));
        assert_ne!(network("::ffff:192.0.2.1"), network("::ffff:192.0.2.2"));
    }
}
