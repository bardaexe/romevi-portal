// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Right } from './types';

/** What each right allows, in the words of the people dialog. */
export const RIGHT_TEXT: Record<Right, { name: string; allows: string; trust?: boolean }> = {
  view: { name: 'See the server', allows: 'Its state and its statistics. Everyone here has it.' },
  players: { name: 'Players', allows: 'Warn, kick, ban, unban and write notes.' },
  whitelist: { name: 'Whitelist', allows: 'Switch the whitelist, and choose who is on it.' },
  resources: { name: 'Resources', allows: 'Start, stop, restart and measure them.' },
  console: { name: 'Console', allows: 'Read the log and run every command.', trust: true },
  settings: { name: 'Settings', allows: 'Change the server’s files, scripts and passwords.', trust: true },
  power: { name: 'Power', allows: 'Restart, stop and start the server.' },
  backups: { name: 'Backups', allows: 'Make, download, put back and delete them.', trust: true },
  setup: { name: 'Set-up', allows: 'Use templates.', trust: true },
};
