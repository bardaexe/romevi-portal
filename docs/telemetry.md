# Player telemetry

Everything a player does in a ROME VI game is recorded and kept for 90 days, for future
anti-cheat work: knowing what real play looks like before writing rules about it (the design is
`romevi-server` `docs/design/SERVER-AUTHORITY.md`, section 8). It is on by default and needs
both sides: a server's owner can turn it off for their server, and a player can turn it off for
themselves in the launcher (Settings › Privacy). Either off: nothing is recorded or sent. A
player who turned it off joins every server as usual; there is no way to require telemetry.

- **ROME VI's own code in the game** (`romevi-client.dll`, built from `romevi-server`
  `crates/romevi-client`) records it and **sends it straight to the portal**, as the
  signed-in player, in compressed batches about once a minute. It never passes through the
  game server: servers are untrusted, and data a server relayed could be forged to frame a
  player.
- The portal checks each batch, keeps it in memory and answers at once; every few minutes it
  writes what it holds to a Cloudflare R2 bucket as Parquet files, one prefix per player. The
  bucket deletes files after 90 days; deleting an account deletes its prefix.
- The privacy page (`/privacy` on the portal) tells players all of this.

This page is the contract between the portal, the launcher and the game.

## 1. Who does what

```text
launcher ──POST /api/v1/launcher/telemetry {server}──▶ portal     (launcher's access token)
   ▲  ◀──────────── {token, expires_in, url} ─────────────┘
   │ pipe: {"op":"telemetry"}, {"op":"telemetry-consent"}
 game ──POST <url>  Authorization: Bearer <token>  (zstd batch)──▶ portal (202)
```

### The launcher (romevi-client repository)

The game has no portal credential of its own; the launcher holds the player's OAuth access
token. The launcher gets the game a **telemetry token**: signed by the portal, an hour long,
naming one account and one server, and good for nothing but sending that player's telemetry
(it reads nothing and changes nothing).

1. `GameLink` (`src-tauri/src/romevi/online.rs`) learns the server's portal id: `play_channel`
   has it as `OnlineServer::id` (a UUID); pass it to `GameLink::start` with the address.
2. A new pipe request, beside `join` and `leave`: `{"op":"telemetry"}`. Same framing as today
   (`REQUEST <n> <nonce> <mac> <payload>`, `RESPONSE …`). The launcher answers it with:

   ```text
   POST {portal}/api/v1/launcher/telemetry
   Authorization: Bearer romevi_at_…
   {"server": "<the server's portal id>"}

   200 {"token": "…", "expires_in": 3600, "url": "https://api.romevi.net/api/v1/telemetry/batches"}
   ```

   and replies to the game `{"ok": true, "value": {"token", "expires_in", "url"}}`, unchanged.
   On `503 telemetry_disabled` it replies `{"ok": false, "error": "…", "code":
   "telemetry_disabled"}`; when signed out or on any other failure, `{"ok": false, "error":
   "…"}`. A `401` means the sign-in ended, as for `join`. While the player has turned gameplay
   telemetry off in Settings › Privacy, the launcher answers `{"ok": false, "error": "…",
   "code": "telemetry_disabled"}` at once, without asking the portal.
3. **The player's choice.** The launcher starts the game with `ROMEVI_TELEMETRY=1` or `0` (the
   player's switch at that moment) and answers a pipe request `{"op":"telemetry-consent"}` with
   `{"ok": true, "value": {"telemetry": bool}}`, read from the current setting, so a change
   applies while the game plays.
4. Nothing else: the launcher never sees, stores or forwards the batches.

### The game (romevi-server repository, `crates/romevi-client`)

1. **Only when the server and the player allow it.** The server's owner turns telemetry off
   with the server.cfg setting `telemetry` (on by default), which the server tells the game
   when it joins. The player's choice comes from the launcher: `ROMEVI_TELEMETRY` at start
   (`0` declines; missing, from an older launcher, allows), then `{"op":"telemetry-consent"}`
   asked every 5 seconds and again before each batch is sent (a launcher that does not know it
   leaves the last answer). Either off: record nothing, drop the records and queued batches,
   ask for no token and forget a held one, send nothing. Turned back on, recording resumes in
   the same session. The portal does not know about either choice; an owner cannot read
   telemetry, redirect it or add to it.
2. **A token.** After joining, ask the launcher (`{"op":"telemetry"}`). Ask again when less
   than five minutes of `expires_in` remain, and once after a `401`. On `telemetry_disabled`
   (from the portal, or from a launcher whose player declined) stop for the session. If the launcher cannot give one, keep recording into the bounded
   queue (step 5) and ask again in a minute.
3. **A session.** On each join make a random UUID (v4) for the session and keep a clock that
   starts at 0 at the join (session time). Batches of the session are numbered from 0.
4. **Record** (section 3): the player's position and heading 10 times a second, and every
   action, shot, hit, damage, death and server decision as it happens.
5. **Send** a batch about every 60 seconds, sooner when it reaches 20 000 records, and one last
   batch when leaving the server: build it (section 2), compress it as **one zstd frame**
   (level 3 is plenty), and

   ```text
   POST <url from the token>
   Authorization: Bearer <telemetry token>
   Content-Type: application/vnd.romevi.telemetry+zstd
   <the compressed batch>
   ```

   Answers:

   | Status | Code | The game |
   | --- | --- | --- |
   | 202 | `{"accepted": n, "duplicate": bool}` | Done (`duplicate`: the portal already had this session and number; still done) |
   | 401 | `invalid_token` | Get a new token once, then send again |
   | 429 | `rate_limited` | Wait for `Retry-After` (seconds), then send again |
   | 503 | `telemetry_disabled` | Stop for the session; drop the queue |
   | 5xx other, network error, timeout | | Send again later (back off: 30 s, 60 s, 120 s), at most 3 more tries |
   | 400, 403, 413 | `bad_batch`, `unsupported_version`, `bad_time`, `bad_content_type`, `wrong_server`, `too_large` | A bug: log the message once and drop the batch; never resend it |

   Telemetry never delays the game or the session: send from a background thread, keep at most
   10 unsent batches (drop the oldest), and drop a batch after its tries. Use a 15 s timeout.
   A resend is the same bytes (same session and number), so the portal keeps it once.
6. Never send telemetry anywhere else, and never through the game server.

## 2. The batch, version 1

The body is one zstd frame. Decompressed, the batch is **little-endian** throughout, with no
padding. `f32` is IEEE 754 single precision; UUIDs are their 16 bytes in RFC 4122 order (as
written: `0193b7d2-…` starts with byte `01`).

### Header (72 bytes)

| Offset | Size | Field | |
| --- | --- | --- | --- |
| 0 | 4 | magic | ASCII `RVTM` |
| 4 | 1 | version | `1` |
| 5 | 1 | flags | `0` |
| 6 | 2 | reserved | `0` |
| 8 | 16 | server | The server's portal id: the same server as the token |
| 24 | 16 | session | The session's random UUID (section 1, step 3) |
| 40 | 4 | seq | `u32`, the batch's number in the session, from 0 |
| 44 | 4 | client_build | `u32`, the game client's version X.Y.Z as X × 100 000 000 + Y × 100 000 + Z (0.1.32 is `100032`; `0` if unknown) |
| 48 | 8 | base_unix_ms | `u64`, the PC's clock (Unix time, milliseconds) at offset 0 |
| 56 | 8 | base_session_ms | `u64`, the session's clock (ms since the join) at offset 0 |
| 64 | 4 | record_count | `u32`, at most 100 000 |
| 68 | 2 | player_count | `u16`, at most 256 |
| 70 | 2 | reserved | `0` |

Then `player_count` **players** (20 bytes each): `player` `u32` (the server's id for a player)
and `account` 16 bytes (that player's portal account id, as the server told the game). List
the players the records name, so the stored records can say whose account was hit; empty is
allowed.

Then `record_count` **records**. Take the base as the time of the batch's first record; each
record's `t` is its time in milliseconds after the base (`u32`, at most 600 000). Records
should be in time order.

### Records

Each record is a kind byte, then `t` (`u32`), then the kind's fields:

| Kind | Name | After `t` | Size with kind |
| --- | --- | --- | --- |
| 1 | position | `x` `f32`, `y` `f32`, `z` `f32`, `heading` `f32` | 21 |
| 2 | action | `action` `u16`, `weapon` `u32`, `entity_kind` `u8`, `entity` `u32`, `arg` `i32` | 20 |
| 3 | shot | `weapon` `u32`, origin `x y z` `f32`×3, direction `x y z` `f32`×3 | 33 |
| 4 | hit | `entity_kind` `u8`, `entity` `u32`, `weapon` `u32`, `bone` `u32`, `distance` `f32` | 22 |
| 5 | damage | `side` `u8`, `entity_kind` `u8`, `entity` `u32`, `weapon` `u32`, `bone` `u32`, `amount` `f32`, `health_after` `f32`, `fatal` `u8` | 28 |
| 6 | death | `entity_kind` `u8`, `entity` `u32`, `weapon` `u32`, `bone` `u32` | 18 |
| 7 | decision | `decision` `u16`, `entity_kind` `u8`, `entity` `u32`, `weapon` `u32`, `value` `f32`, `code` `u32` | 24 |

- **position**: the player's ped, world coordinates in metres (`GET_ENTITY_COORDS`) and
  heading in degrees (`GET_ENTITY_HEADING`): the vector4. 10 a second, in a vehicle too.
- **action**: something the player did. `action` codes below; `weapon` the weapon in hand;
  `entity` what it was done to (a vehicle entered); `arg` per action.
- **shot**: every round fired, as a ray: where it left (the muzzle or the camera, whichever the
  game uses to aim) and the direction, a **unit vector** (length 1 ± 0.01).
- **hit**: the player's shot or blow hit something: what (`entity_kind`, `entity`), with what,
  which bone, and the distance in metres from the player (0 to 10 000).
- **damage**: `side` `0` taken by the player, `1` given by the player. `entity` is the other
  party (who hit them, or whom they hit); `amount` ≥ 0; `health_after` the health of whoever
  took it, or `-1` if unknown; `fatal` `1` if it killed.
- **death**: the player died; `entity` the killer if known.
- **decision**: what the server ordered, as the game received it. `decision` codes below;
  `entity` whom it concerns; `value` and `code` per decision.

`entity_kind`: `0` none (then `entity` is ignored), `1` player (`entity` is the server's player
id), `2` ped, `3` vehicle, `4` object (`entity` is the server's id for a shared one, from
`1 << 20`; `0` for one only the player's game has). `weapon`: the weapon's hash as `u32` (`0` none or unarmed). `bone`: the
ped bone tag (`31086` is the head), `0` if none. `side` and `fatal` are `0` or `1`. Every
`f32` must be finite; coordinates are within 100 000 of 0.

**Action codes** (`u16`; the portal accepts any, so new ones need no portal change; codes from
1000 are for experiments):

| Code | Action | `entity` | `arg` |
| --- | --- | --- | --- |
| 1 | shoot: trigger pressed (each round is also a shot record) | | |
| 2 | aim start | what the aim is on, if any | |
| 3 | aim stop | | |
| 4 | melee | the target, if any | |
| 5 | reload | | rounds loaded |
| 6 | enter a vehicle | the vehicle | seat (`-1` driver) |
| 7 | exit a vehicle | the vehicle | seat |
| 8 | interaction | what it was with | an interaction code the game defines |
| 9 | weapon switch (`weapon`: the new one) | | |
| 10 | jump | | |
| 11 | climb or vault | | |
| 12 | take cover | | |
| 13 | leave cover | | |
| 14 | ragdoll (fell, knocked down) | | |
| 15 | projectile launched | | speed (m/s) |
| 16 | explosion claimed | the shared vehicle, if one exploded | explosion type |
| 17 | fire claimed | the shared vehicle, if one burns | `0` ground, `1` player, `2` shared vehicle, `3` other |
| 18 | pickup claimed | the pickup | |
| 19 | shared door opened nearby | the door | `1` if it was locked |
| 20 | dealt with a street entity | the entity | `1` got into a street car, `2` hurt a street pedestrian |

**Decision codes** (`u16`, the same rule):

| Code | Decision | `entity` | `value` | `code` |
| --- | --- | --- | --- | --- |
| 1 | damage applied | who took it | amount | |
| 2 | death | who died | | |
| 3 | respawn | the player | | |
| 4 | hit refused | the target | | the server's reason |
| 5 | seat granted | the vehicle | seat | |
| 6 | seat refused | the vehicle | seat | the server's reason |
| 7 | position set by the server | the player | | |
| 8 | health set | whom | health | |
| 9 | weapon given | whom | ammunition | |
| 10 | weapon removed | whom | | |
| 11 | explosion shown (ordered) | | scale | explosion type |
| 12 | projectile copy shown | | speed | |
| 13 | fire ordered | | | `0` ground, `1` player, `2` vehicle |
| 14 | explosion refused | | | the server's reason |
| 15 | launch refused | | | the server's reason |
| 16 | fire refused | | | the server's reason |
| 17 | vehicle brought in: accepted | the vehicle | | |
| 18 | vehicle brought in: refused | the vehicle | | the server's reason |
| 19 | seat ordered | the vehicle | seat (`-2` out) | |
| 20 | simulation of a vehicle | the vehicle | `1` taken, `0` given up | |
| 21 | pickup granted | the pickup | | |
| 22 | pickup refused | the pickup | | the server's reason |
| 23 | door lock applied | the door | `1` locked, `0` unlocked | |
| 24 | simulation of a ped | the ped | `1` taken, `0` given up | |
| 25 | ped task started | the ped | task number | task kind `0`-`7` |
| 26 | simulation of an object | the object | `1` taken, `0` given up | |
| 27 | street squares given to this game | | how many | `1` streets shared, `0` not |
| 28 | street entities accepted | | how many in one answer | |
| 29 | street entity refused | the entity | | `5` limits, `11` another game's square, `12` double |

### Checks

The portal refuses a batch (and keeps none of it) when: the token is missing, expired or not a
telemetry token (`401 invalid_token`); `server` is not the token's (`403 wrong_server`); the
body is over 256 KiB, decompresses to over 4 MiB, or holds over 100 000 records (`413
too_large`); the content type is not `application/vnd.romevi.telemetry+zstd`
(`bad_content_type`); the version is not 1 (`unsupported_version`); `base_unix_ms` is more than
two days ago or a day ahead (`bad_time`); or anything else is off (`bad_batch`, whose message
names the record and field, such as `record 12: shot direction must be a unit vector (its
length is 2)`): the magic, flags or reserved bytes, a nil server or session, an unknown kind, an
`entity_kind` over 4, a `side` or `fatal` over 1, a `t` over 600 000, a value that is not
finite or out of range, bytes missing or left over. A player may send 8 batches at once, then
one per 15 seconds (`429 rate_limited`).

### Example

A batch from session `6f1c2a9e-0d3b-4a7e-9c55-1b2d3e4f5a6b` on server
`0193b7d2-4c1e-7a00-8f00-00000000beef`, number 3, client_build 12 (version 0.0.12), base
`1765620000000` (Unix ms) and 180 000 ms into the session; one player named (server id 2, account
`0193b7d2-0000-7000-8000-000000000002`); a position (100, -200, 30.5, heading 180) at t 0 and
a shot (weapon `0x1B06D571`) from (100, -200, 31.5) towards (0.6, 0.8, 0) at t 120. 146 bytes
before compression:

```text
0000  52 56 54 4d 01 00 00 00 01 93 b7 d2 4c 1e 7a 00   RVTM, v1, flags, reserved, server…
0010  8f 00 00 00 00 00 be ef 6f 1c 2a 9e 0d 3b 4a 7e   …server, session…
0020  9c 55 1b 2d 3e 4f 5a 6b 03 00 00 00 0c 00 00 00   …session, seq 3, client_build 12
0030  00 25 27 17 9b 01 00 00 20 bf 02 00 00 00 00 00   base_unix_ms, base_session_ms
0040  02 00 00 00 01 00 00 00 02 00 00 00 01 93 b7 d2   2 records, 1 player, reserved; player 2…
0050  00 00 70 00 80 00 00 00 00 00 00 02 01 00 00 00   …its account; kind 1, t 0…
0060  00 00 00 c8 42 00 00 48 c3 00 00 f4 41 00 00 34   …x, y, z, heading…
0070  43 03 78 00 00 00 71 d5 06 1b 00 00 c8 42 00 00   …; kind 3, t 120, weapon, origin…
0080  48 c3 00 00 fc 41 9a 99 19 3f cd cc 4c 3f 00 00   …origin, direction…
0090  00 00                                             …direction
```

The portal's own encoder (`crates/api/src/features/telemetry/wire.rs`, module `encode`) writes exactly
this; its tests and the API tests send batches built with it.

### Changing the format

A change in the layout is a new `version`; the portal keeps reading the versions games still
send. New action and decision codes need no new version.

## 3. What is stored

Each flush writes, per player and server, one Parquet file (zstd) at
`telemetry/v1/account=<account id>/date=<YYYY-MM-DD>/<server id>-<time>-<instance>.parquet` in
the bucket (`date` is the portal's UTC day of writing). One row per record; every kind shares
one table and leaves the columns it does not use null:

| Column | Type | |
| --- | --- | --- |
| `account` | string | The player (from the token) |
| `server`, `session` | string | From the batch |
| `batch_seq`, `client_build` | int64 | From the batch |
| `received_at` | timestamp (ms, UTC) | When the portal accepted the batch |
| `time` | timestamp (ms, UTC) | `base_unix_ms + t`: the PC's clock |
| `session_ms` | int64 | `base_session_ms + t` |
| `kind` | string | `position`, `action`, `shot`, `hit`, `damage`, `death`, `decision` |
| `x`, `y`, `z`, `heading` | float | position |
| `action`, `decision` | int32 | The codes |
| `weapon` | int64 | The hash (null for 0) |
| `entity_kind` | string | `player`, `ped`, `vehicle`, `object` (null for none) |
| `entity` | int64 | |
| `entity_account` | string | The account of an `entity` player, from the batch's players |
| `arg` | int32 | action |
| `origin_x/y/z`, `dir_x/y/z` | float | shot |
| `bone` | int64 | hit, damage, death |
| `distance` | float | hit |
| `side` | string | damage: `taken` or `given` |
| `amount`, `health_after`, `fatal` | float, float, boolean | damage (`health_after` null when unknown) |
| `value`, `code` | float, int64 | decision |

Every value is the player's game's claim: the game runs on the player's PC. Telemetry is the
evidence future anti-cheat checks will weigh, not a verdict.

The portal keeps batches in memory until written (about 64 MB at most per API instance) and
writes every three minutes, sooner when half full, and on shutdown. When R2 cannot be reached
the batches wait for the next flush; past the cap the oldest are dropped and logged. A batch
whose account was deleted meanwhile is not written. Deleting an account deletes the account's
prefix at once and again ten minutes later (for files another instance was writing at that
moment). Setting up the bucket: [deploy.md](deploy.md#player-telemetry-cloudflare-r2).
