# Community benchmark

Frame rate, stability and memory measured by the ROME VI launcher on players' own PCs, shared one
session at a time and published as one file: `GET /api/v1/bench/aggregate`.

## How a session gets here

1. When a play session of a channel build ends, the launcher keeps it on the PC
   (`<workspace>/bench/sessions.jsonl`, shown to the player as "All your sessions") and, unless
   the player turned **Share play sessions** off (Settings › Privacy; it starts off for a player
   who had chosen "Never ask to share"), sends it with its sign-in (`POST /api/v1/bench`). A
   launcher that is not signed in sends nothing; the session stays on the PC.
2. A player can also share a session by hand from its report (**Share this session**), which
   shows the exact payload first.
3. The portal checks the account and the payload, keeps it, and answers with the row it counts
   in and that row's level, or with the reason it was refused. The launcher writes the answer to
   the build's log and keeps the session on the PC either way.

The endpoint's limits hold for the automatic path as for the manual one: the launcher's token,
10 sessions a minute per account, the payload's size cap (`too-large`), the account checks
below, and one kept session per account, channel, build, GPU model, launch configuration, OS
and runner (a newer one replaces it).

Nothing in a payload is typed by the player: the launcher measures the session and detects the
hardware, and every text goes through its scrub of names and folders. No log is sent.

A player sees and removes what they shared on the website's Account page (or from the launcher):
`GET` / `DELETE /api/v1/bench/mine`. Deleting the account deletes it too.

## The payload

`bench-v2`, a compact JSON object: [crates/api/src/features/bench/bench-v2.schema.json](../crates/api/src/features/bench/bench-v2.schema.json),
also served at `GET /api/v1/bench/schema`. Every key is required (`null` where a value is unknown
and the type allows it) and no other key is allowed.

What changed from the old `bench-v1` (vilauncher-bench, GitHub issues): `v` is 2; `ch`, the
channel (`release`, `beta`, `alpha`, `dev`) replaces `p`, the repository; `bv`, the build's
version as its channel feed names it, is new; `b` is now `zip:` + the SHA-256 of the channel
package as downloaded (or `git:` + a commit for a build made from source); `log` is gone.

## What is checked

In this order, stopping at the first failure. The code is what the refusal carries and what the
shared fixtures (`crates/api/tests/bench/invalid/<code>--<name>.json`) are named by; the launcher
runs the same checks on the same fixtures before it offers a session.

| Check | Code |
| --- | --- |
| Payload text at most 8192 bytes | `too-large` |
| Valid JSON, and an object | `not-json`, `not-object` |
| `v` is 2 | `version` (`missing-field` when absent) |
| The schema: required keys, no unknown keys, types, ranges, lengths, patterns | `missing-field`, `unknown-field`, `type`, `range` |
| `fps.p1 <= fps.p5 <= fps.med` | `lows-order` |
| `fps.bands` sum to 100 ± 1 | `bands-sum` |
| `fps.avg` within what the bands allow (each band's share within ±1 point; bands 60+, 30-60, 20-30, 10-20, 5-10, under 5, the top band ending at 1000), and `avg >= 0.99 × p1`; tolerance 0.05 | `avg-bounds` |
| `fps.t0 <= fps.t1 <= len + 1` | `reading-window` |
| With `fps.iv`: `n <= 2 × (t1 - t0 + 1) / iv + 2` | `reading-count` |
| `mem.ram <= ram + 8`, `mem.vram <= vram + 0.5` | `mem-ram`, `mem-vram` |
| `tel.dips <= fps.n`, `tel.dips` null or 0 without `fps`, `tel.ttff <= len + 1` | `tel-counts` |
| `run` is null unless `os` is `macos` | `runner-os` |

Around the payload, for the account (403 unless noted):

| Check | Code |
| --- | --- |
| A launcher sign-in sent the payload (a browser session does not) | 401 |
| No more than 10 sessions a minute per account | 429 |
| A moderator has not excluded the account | `excluded` |
| The account has a confirmed email | `untrusted` |
| The account is at least 7 days old | `account-age` |
| Dev sessions come from developer accounts | `channel` |
| No other account shared exactly the same `fps` for this channel and build (409) | `duplicate` |

Frame generation on (`cfg.fg: true`) is accepted and kept in its own rows.

**One contribution per (account, channel, build, GPU model, launch configuration, OS, runner)**:
a newer one under the same key replaces the older, and the answer says `replaced: true`.

## How the numbers are made

`crates/api/src/features/bench/aggregate.rs`, rebuilt at most every five minutes (and at once after a
change on that instance).

- **Rows**: channel → build → configuration (`rt`, `up`, `fg`, `run`, `os`; `null` is its own
  value) → GPU class. Each build also carries the newest `version` its sessions named.
- **GPU class**: the normalised model (`crates/api/src/features/bench/gpu.rs`, checked against
  `tests/bench/gpu-normalise.json`) plus " class". A model with fewer than 2 accounts in a build
  and configuration is shown under its tier from `crates/api/src/features/bench/gpu-tiers.json` instead;
  a model without a tier keeps its own row. `tiers` is published so the launcher rolls up the
  same way.
- **One vote per account**: within a row each account counts once (its most recent
  contribution) with equal weight.
- **Level**: `none` below 2 accounts (only `n` and `pcs` are published; every statistic is
  `null`), `early` from 2 accounts, `full` from 5 accounts on at least 3 PCs. A PC is a distinct
  (GPU model, CPU, RAM).
- **Statistics** per row: `fps` (median and interquartile range of the contributors' medians,
  median 1 % low, how many had readings); `hours` and `crashes_per_hour`; `mem` (median and 90th
  percentile of peak RAM and video memory, share that reached the card's limit); `tel` (median
  time to first frame, median pipeline cache hit rate `ploaded / (pmade + ploaded)`, share with a
  refused pipeline, device-removed events per hour, median dips per hour); `kp` (per known
  problem, the share of contributors it fired for). Each uses the contributions that report it
  and is `null` when none do.
- **Quantiles** interpolate between closest ranks (R type 7). Frame rates, GB, hours and seconds
  are rounded to 1 decimal; shares and rates to 2.
- **Dev** rows are only in the aggregate a developer's launcher reads.
- The file has no account ids, names or times, only the `generated` date.

The data collected by the old GitHub-based benchmark (vilauncher-bench) was not carried over: it
measured other projects' builds, not ROME VI channel builds.
