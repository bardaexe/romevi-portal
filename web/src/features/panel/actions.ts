// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Logged } from './types';

/** What each action is called here; one without a name shows as the API has it. */
const DID: Record<string, string> = {
  'players.warn': 'Warned',
  'players.kick': 'Kicked',
  'players.ban': 'Banned',
  'players.unban': 'Unbanned',
  'players.note': 'Wrote a note on',
  'players.forget_note': 'Deleted a note on',
  'whitelist.on': 'Switched the whitelist on',
  'whitelist.off': 'Switched the whitelist off',
  'whitelist.message': 'Changed what the whitelist tells refused players',
  'whitelist.add': 'Put on the whitelist:',
  'whitelist.change': 'Changed on the whitelist:',
  'whitelist.remove': 'Took off the whitelist:',
  'whitelist.kick': 'Took off the whitelist, to be kicked:',
  'resources.run': 'Resource:',
  'profiler.start': 'Measured',
  'profiler.read': 'Downloaded the recording',
  'profiler.stop': 'Stopped measuring',
  'console.run': 'Ran the command',
  'files.write': 'Changed',
  'secrets.set': 'Set the password',
  'power.start': 'Started the server',
  'power.restart': 'Asked for a restart',
  'power.stop': 'Asked for a stop',
  'power.cancel': 'Called off a restart or stop',
  'power.kill': 'Ended the server’s process',
  'backups.make': 'Made a backup',
  'backups.remove': 'Deleted the backup',
  'backups.restore': 'Asked to put back the backup',
  'backups.cancel': 'Called off putting back a backup',
  'backups.read': 'Downloaded the backup',
  'setup.upload': 'Uploaded a template',
  'setup.apply': 'Used the template',
  'people.add': 'Added',
  'people.change': 'Changed the rights of',
  'people.remove': 'Removed',
  'figures.forget': 'Deleted the statistics',
};

const CAME: Record<string, string> = {
  not_allowed: 'Refused by the server',
  unavailable: 'Not possible there',
  server_away: 'Not connected',
  no_answer: 'No answer',
  given: 'Given, outcome not known',
};

/** What the API puts before an action of the server's own console. */
const CONSOLE = 'console:';

/** Who did it. */
export const doer = (line: Logged) => line.username ?? (line.action.startsWith(CONSOLE) ? 'The server’s console' : 'A deleted account');

/** What was done, and to what. */
export function did(line: Logged) {
  const action = line.action.replace(CONSOLE, '');
  return `${DID[action] ?? action} ${line.target}`.trim();
}

/** Why it did not happen; null when it did. */
export const cameToNothing = (line: Logged) => (line.outcome === 'done' ? null : (CAME[line.outcome] ?? 'Failed'));
