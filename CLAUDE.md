# ROME VI portal: notes for Claude Code

@AGENTS.md

AGENTS.md above is the whole guide. In short:

- Before you say it works: `cargo fmt`, clippy with `-D warnings`, `cargo test --locked`,
  `python scripts/check-layers.py`, `python scripts/check-licenses.py`, and in `web/`
  `npm run typecheck`, `npm run lint:layers`, `npm test`, `npm run build`. Report the real
  result lines.
- Migrations are new, additive files; never edit an applied one. Paths and fields stay; renamed
  paths keep an alias.
- A push to `main` deploys (website on Vercel, API on Railway): push only after the checks pass.
- Never read or print secrets, environment values or production data.
