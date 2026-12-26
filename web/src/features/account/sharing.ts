// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ProfileField, ProfileShares } from './api';

/** The fields you decide about for each server, in the order the API and the prompts show them: label, and the word in a sentence. */
export const PROFILE_FIELDS: [ProfileField, string, string][] = [
  ['email', 'Email', 'email address'],
  ['about', 'About you', 'about text'],
];

function list(items: string[]): string {
  return items.join(' and ');
}

/** One line on what a server gets from you, and what it may not ask for again. */
export function shareSummary(fields: ProfileShares['fields']): string {
  const named = (decision: string) => PROFILE_FIELDS.filter(([field]) => fields[field] === decision).map(([, , word]) => word);
  const shared = named('shared');
  const never = named('never');
  const gets = shared.length ? `Gets your ${list(shared)}.` : 'Gets neither your email address nor your about text.';
  return never.length ? `${gets} Won't ask again for your ${list(never)}.` : gets;
}
