# Notices and credits

Copyright (c) 2026 ROME VI and the ROME VI contributors.

The ROME VI portal, the website (`web/`) and the API (`crates/`, `migrations/`, `deploy/`,
`docs/`), is free software under the GNU General Public License, version 3 or later (`LICENSE`).
Its source is at https://github.com/bardaexe/romevi-portal. This file credits what the portal is
built with that is not ROME VI's own work, and the website's Licenses page (`/licenses`) credits
everyone whose work is in any part of ROME VI.

## Credits

The portal's code is ROME VI's own; it takes no code from other projects. It is built with the
fonts, libraries and services below, under their own licenses.

## Fonts

Installed from npm (Fontsource) and served with the website.

| Font | Copyright | License |
|---|---|---|
| Inter | Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter) | SIL Open Font License 1.1 (`LICENSES/OFL-1.1.txt`) |
| Schibsted Grotesk | Copyright 2023 The Schibsted-Grotesk Project Authors (https://github.com/schibsted/schibsted-grotesk) | SIL Open Font License 1.1 (`LICENSES/OFL-1.1.txt`) |
| Yellowtail | By Astigmatic (Brian J. Bonislawsky); the font ships no copyright line | Apache License 2.0 (`LICENSES/Apache-2.0.txt`) |

## Libraries under their vendors' own terms

These are not free software. They are installed from npm when the website is built and are not
part of this repository; their terms bind whoever builds and runs the website. The GPL does not
cover them, and a copy of the website you share is under the GPL only for the code of this
repository. `LICENSE-EXCEPTION.md` gives the additional permission (GPL section 7) to combine
the website with them.

| Library | Vendor | Terms |
|---|---|---|
| `stream-chat`, `@stream-io/logger`, `@stream-io/state-store` (messages) | Stream.io, Inc. | Stream's source code license agreement (the `LICENSE` file in each package) |
| `botid` (bot protection on sign-up and sign-in) | Vercel, Inc. | Licensed for use with Vercel BotID under the Vercel Terms of Service |

## Other libraries

The website is built with React, React Router, TanStack Query, Base UI, Floating UI, Motion,
Lucide, Sonner, React Virtuoso, NumberFlow, country-flag-icons, clsx, class-variance-authority
and Vercel Analytics and Speed Insights, among others: MIT, ISC, Apache-2.0 and 0BSD. Every
package the built website contains, with its license text, is listed in
`THIRD-PARTY-LICENSES.txt`, which `npm run build` makes (`web/scripts/third-party-notices.mjs`)
and the portal serves at https://portal.romevi.net/THIRD-PARTY-LICENSES.txt.

Build tools that are not part of the website (Vite, Tailwind CSS, TypeScript, Vitest, and
Lightning CSS under the Mozilla Public License 2.0) are under their own licenses.

## Names and pictures

The names "ROME VI" and "Rage Online Modding Engine VI" and the ROME VI logos and artwork are
not covered by the GPL: see `TRADEMARKS.md`. Game names, pictures and marks belong to their
owners.
