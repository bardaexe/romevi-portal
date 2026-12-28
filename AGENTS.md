# Working on the ROME VI portal: a guide for contributors and coding agents

This file is for everyone who changes this repository, people and AI coding agents alike. It says
how work is done here so a change arrives ready to deploy. [CONTRIBUTING.md](CONTRIBUTING.md) has
the license terms and the contributor agreement; [README.md](README.md) and [docs/](docs/) describe
the API, the security design and the deployment.

**Agents:** read this file and CONTRIBUTING.md before your first edit. If a request conflicts
with a hard rule, the rule wins: stop and say so in your answer.

## What is here

| Path | What |
|---|---|
| `crates/api/` | The API (`romevi-portal-api`, binary `portal-api`): Rust, axum, PostgreSQL. Tests in `tests/` run against a real PostgreSQL |
| `migrations/` | The database schema, applied by the API on start |
| `web/packages/social/` | Friends, messages and support as one package (`@romevi/social`): the website, the launcher and the in-game overlay build from it. Its [README](web/packages/social/README.md) says what a host brings |
| `web/` | The website: React, TypeScript, Tailwind, Base UI, a static build. `web/api/` holds the Vercel Functions (the proxy to the API, a server's page as HTML), `web/build/` writes the public pages' HTML, `web/shared/` what all of them read. A new page needs its address in `vercel.json` too |
| `deploy/` | Dockerfiles, `docker-compose.yml`, Caddyfile |
| `docs/` | API, community benchmark, telemetry, security, deployment |
| `scripts/` | `check-layers.py`, `check-licenses.py`, release scripts |

The API (`crates/api/src`) is in layers, lowest first: `platform` (knows no feature), `identity`
(who is asking), `state.rs` (`AppState`), `features/<name>` (one feature each: `mod.rs` its facade
and routes, `routes.rs`, `store.rs` its SQL, `model.rs`), and `app` (router, serving, CLI,
housekeeping, middleware: the only part that knows every feature). A feature uses another only
along an edge listed in `scripts/check-layers.py` and only through its `mod.rs`. SQL stands only
in `store.rs` files, `identity/`, `platform/signing.rs` and `app/`.

The website (`web/src`): `ui/` building blocks without data, `lib/` tools that know no feature,
`shell/` the frame, `features/<name>/` one folder each (another feature only through its
`index.ts`; API requests only in the feature's `api.ts`), `app/` start-up and the router.
`web/packages/social` stands below all of them and knows nothing of the website: a change there also
reaches the launcher and the in-game overlay, so its words go in `src/messages.ts`, its sides are logical
(`ps-`, `end-`), and what differs between the apps goes through `SocialHost`.
`node scripts/check-layers.mjs` in `web/` checks it.

## Hard rules

1. **No secrets, no personal data.** No keys, tokens, passwords, `.env` files, database URLs with
   credentials, real accounts, emails or home-folder paths in commits, logs, tests or docs. The
   API's secrets stay with the API; the website gets only its two public variables. Look at
   `git diff --staged` before every commit.
2. **Licenses:** everything here is under the ROME VI Source-Available License
   (`LicenseRef-ROMEVI-1.0`). GPL code never goes into this repository. A new source file starts
   with its license header (`python scripts/check-licenses.py --fix`).
3. **Migrations are additive and never edited.** A schema change is a new numbered file in
   `migrations/` (`CREATE TABLE`, a nullable or defaulted `ADD COLUMN`, `CREATE INDEX IF NOT
   EXISTS`). No `DROP`, `RENAME`, type change or row rewrite: the old and the new API run against
   the same schema while a deploy overlaps. `tests/migrations.rs` fails if an applied one changes.
4. **The wire is a contract.** Paths, fields, error codes and the MCP tools stay as they are; a
   renamed path keeps the old one as an alias. The launcher, game servers and the docs site use
   this API.
5. **Accounts are for people 18 or older.** Gameplay telemetry is part of playing on servers:
   players and servers cannot turn it off (owner's decision, 2026-12-22). It is disclosed in full,
   the launcher has the player accept it before the first join, and a text that says less than what
   is recorded is a bug. Change the texts before recording anything new.
6. **Don't touch `deploy/`, the Vercel or Railway settings, or the release scripts** unless the
   owner asked for exactly that change.

## How code is written here

- One feature per folder, one job per file, small functions, sections spaced apart. Unrelated
  features don't reach into each other.
- Sizes: an API source file at most 600 lines without its tests (aim 400), a function at most
  60 lines outside store files. The website's caps are in `web/scripts/check-layers.mjs`.
- **No magic numbers.** A number whose meaning isn't obvious is a named constant with a short doc
  comment (`PASSWORD_MAX`, `LINK_LIFETIME`); for a hash, offset or protocol value the comment
  also says where it comes from.
- **No cryptic short names.** Names are written out (`server`, `error`, `record`, not `s`, `e`,
  `r`); only loop counters, coordinates, `e` for an event in a handler, `a`/`b` in a comparator
  and `_` stay short. Imports are fine, cryptic aliases are not.
- A feature's housekeeping deletes (`CLEANUP`) and CSRF exemptions (`CSRF_EXEMPT`) are its own
  constants; `app` collects them.
- The website shares the launcher's look (the launcher's `docs/DESIGN.md` and `src/styles.css`;
  `web/src/index.css` repeats its tokens).
- **Tests never depend on timing** and must run on Linux (the API deploys in a Linux container).

## Build, test, check

Rust stable and Node 22+. The dev runner downloads PostgreSQL once; no Docker needed.

```sh
cargo fmt                                   # whole crate, then `cargo fmt --check` is clean
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked                         # unit tests and the API end to end
python scripts/check-layers.py
python scripts/check-licenses.py
cd web && npm run typecheck && npm run lint:layers && npm test && npm run build
```

Run locally: `cargo run -p romevi-portal-api --example dev` (API on http://127.0.0.1:8080) and
`npm run dev` in `web/`. The API's tests read the documentation from a romevi-docs checkout
beside this one (`../romevi-docs`) or `PORTAL_DOCS_DIR`.

## Git and deploys

- Small changes go straight on `main`. Use a branch (and a worktree) only for a multi-phase plan
  or for agents working in parallel.
- Commit everything you change, in focused commits whose message says what and why. Outside
  contributors sign off (CONTRIBUTING.md).
- **A push to `main` deploys production**: the website on Vercel, the API on Railway. Push only
  after every check above passes, and say in the report what the deploy changes.

## For AI agents

- Read the files you change and the tests beside them first. Search for every caller before you
  change a signature or a route.
- Run the checks yourself and report their real result lines. Say what you could not run.
- Keep the diff to what was asked; put other ideas in your report, not in the code.
- Open design questions go to the owner first. Once the owner has decided, Opus 5.6
  researches, writes the plan and carries it out right after, with no second approval. While
  working, don't stop to ask what you can decide sensibly: decide, and list the decisions in your
  report.
- Subagents: as many as help, one per coherent piece of work (a repository, a feature, a research
  topic), never one per file. Agents working in parallel each get their own worktree, branch and
  `CARGO_TARGET_DIR`; the coordinating agent merges.
- Keep parallel builds few and cap their jobs (`-j`): the machine is shared.
- An agent that only runs tests or checks and reports the result uses a light model (Sonnet, low
  effort); judging a failure and fixing it stays with Opus.
- Check long-running subagents regularly; resume work a usage limit stopped once it resets.
- Stop only processes you started (the dev API and its PostgreSQL included). Never read or print
  secrets, environment values or production data.
- No time estimates in plans or reports.
- **Plans, research notes and work logs are temporary.** When the work one describes is finished
  and merged, delete it in the same work; move what still holds into the lasting docs first.
  Never leave a finished plan behind, and never keep one "for history": git has it.
