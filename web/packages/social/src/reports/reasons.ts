// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReportKind } from '../api';
import { englishText, type SocialKey, type Text } from '../text';

/** The API's reason codes and the message each reads as. */
export const REASONS: Record<ReportKind, readonly (readonly [string, SocialKey])[]> = {
  player: [
    ['cheating', 'reports.player.cheating'],
    ['harassment', 'reports.player.harassment'],
    ['hate', 'reports.player.hate'],
    ['scam', 'reports.player.scam'],
    ['name_or_picture', 'reports.player.nameOrPicture'],
    ['other', 'reports.player.somethingElse'],
  ],
  server: [
    ['inappropriate', 'reports.server.inappropriate'],
    ['scam', 'reports.server.scam'],
    ['cheats', 'reports.server.cheats'],
    ['impersonation', 'reports.server.impersonation'],
    ['other', 'reports.server.somethingElse'],
  ],
};

export function reasonLabel(kind: ReportKind, reason: string, text: Text = englishText) {
  const key = REASONS[kind].find(([code]) => code === reason)?.[1];
  return key ? text(key) : reason;
}
