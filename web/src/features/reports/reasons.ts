// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReportKind } from './api';

/** The API's reason codes and how they read. */
export const REASONS: Record<ReportKind, [string, string][]> = {
  player: [
    ['cheating', 'Cheating'],
    ['harassment', 'Harassment or bullying'],
    ['hate', 'Hate speech'],
    ['scam', 'Scam or fraud'],
    ['name_or_picture', 'Offensive name or picture'],
    ['other', 'Something else'],
  ],
  server: [
    ['inappropriate', 'Inappropriate content'],
    ['scam', 'Scam or fraud'],
    ['cheats', 'Sells or allows cheats'],
    ['impersonation', 'Pretends to be someone else'],
    ['other', 'Something else'],
  ],
};

export function reasonLabel(kind: ReportKind, reason: string) {
  return REASONS[kind].find(([code]) => code === reason)?.[1] ?? reason;
}
