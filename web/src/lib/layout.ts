// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/**
 * The one page column every signed-in page uses: the whole width between the sidebar and the
 * friends list, 48 px sides (24 px on phones), wider where a phone's notch or rounded corner
 * would cover them (landscape).
 */
export const PAGE_COLUMN =
  'w-full pr-[max(24px,env(safe-area-inset-right))] pl-[max(24px,env(safe-area-inset-left))] sm:pr-[max(48px,env(safe-area-inset-right))] sm:pl-[max(48px,env(safe-area-inset-left))]';

/** Long explanations inside the column keep a readable line length. */
export const READABLE = 'max-w-[680px]';

/** The friends rail on the right of wide screens. */
export const FRIENDS_RAIL = 'w-[clamp(248px,20vw,288px)]';
