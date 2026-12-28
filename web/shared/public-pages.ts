// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/** The portal's own address, for canonical links and share pictures. */
export const PORTAL = 'https://portal.romevi.net';

/** What search engines and shared links say about a page. */
export interface PageHead {
  /** The whole title, as the browser's tab shows it. */
  title: string;
  description: string;
  /** The page's one address on the portal; left out where a page has none of its own. */
  path?: string;
  /** A picture for shared links, as a path on the portal. */
  picture?: string;
  /** The picture is an icon, not a banner. */
  smallPicture?: boolean;
  /** Keep the page out of search results. */
  hidden?: boolean;
}

/** The pages everyone can open without an account, each with what a reader without JavaScript gets. */
export const PUBLIC_PAGES = {
  browse: {
    title: 'GTA VI multiplayer servers: live list · ROME VI',
    description: 'Community servers for GTA VI that are online now on ROME VI, with player counts, countries and tags.',
    path: '/browse',
    heading: 'Server list',
    text: 'Community servers for GTA VI that are online now. The live list needs JavaScript. Anyone can look; to play you need a free ROME VI account, the ROME VI launcher and your own copy of GTA VI.',
  },
  downloads: {
    title: 'Download ROME VI: launcher, mod and server',
    description: 'The ROME VI launcher for Windows and Linux, the mod for other game runtimes, and the dedicated server. You need your own copy of GTA VI.',
    path: '/downloads',
    heading: 'Downloads',
    text: 'The ROME VI launcher for Windows and Linux, the mod for other game runtimes, and the dedicated server. The list of files needs JavaScript. To play you need a free ROME VI account and your own copy of GTA VI.',
  },
  privacy: {
    title: 'Privacy · ROME VI',
    description: 'What the ROME VI portal, launcher and game client record about you, why, where it is kept and for how long.',
    path: '/privacy',
    heading: 'Privacy',
    text: 'What the ROME VI portal, launcher and game client record about you, why, where it is kept and for how long. The full text needs JavaScript.',
  },
  licenses: {
    title: 'Licenses and credits · ROME VI',
    description: 'What each part of ROME VI is licensed under, and whose work it is built on.',
    path: '/licenses',
    heading: 'Licenses and credits',
    text: 'What each part of ROME VI is licensed under, and whose work it is built on. The full text needs JavaScript.',
  },
} as const satisfies Record<string, PageHead & { heading: string; text: string }>;

/** Where a visitor goes on: shown under the public pages. */
export const SITE_LINKS = [
  { href: 'https://romevi.net/', label: 'romevi.net' },
  { href: 'https://docs.romevi.net/', label: 'Docs' },
  { href: 'https://docs.romevi.net/owners/install', label: 'How to host a server' },
] as const;

export const NOT_AFFILIATED = 'ROME VI is a community project. It is not affiliated with or endorsed by Rockstar Games or Take-Two Interactive.';
