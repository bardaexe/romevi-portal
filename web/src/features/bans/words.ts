// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Appeal, Fact, Names, Outcome } from './api';

/** The fewest and most characters in an appeal (the service checks them too). */
export const APPEAL_MIN = 20;
export const APPEAL_MAX = 4000;
/** Appeals to one ban: the first, and one more on new facts. */
const APPEALS_MAX = 2;

/** What a player may do about a ban now, from their appeals to it. */
export type Next = 'appeal' | 'waiting' | 'new_facts' | 'done';

export function next(appeals: Appeal[], ban: number): Next {
  const mine = appeals.filter((appeal) => appeal.ban_number === ban);
  if (mine.some((appeal) => !appeal.decided_at)) return 'waiting';
  if (mine.length >= APPEALS_MAX) return 'done';
  return mine.length ? 'new_facts' : 'appeal';
}

/** The answers to an appeal, for staff to choose from. */
export const ANSWERS: { outcome: Outcome; label: string; hint: string }[] = [
  { outcome: 'upheld', label: 'The ban stays', hint: 'Nothing changes.' },
  { outcome: 'split', label: 'Free a PC', hint: 'The parts you choose leave the ban for good: a used or shared PC. The account stays banned.' },
  { outcome: 'account_only', label: 'Ban the account only', hint: 'The ban recognises no PC any more.' },
  { outcome: 'lifted', label: 'Lift the ban', hint: 'The account can join every server again.' },
];

/** What an answer to an appeal means, for the player. */
export const OUTCOMES: Record<string, string> = {
  upheld: 'The ban stays.',
  lifted: 'The ban was lifted.',
  split: 'Your PC was taken out of the ban.',
  account_only: 'The ban holds for the account only, not for the PC.',
};

/** A service's word for people: `needs_another` reads "Needs another". */
export function words(text: string): string {
  const spaced = text.replace(/[_.]/g, ' ').replace(/ id$/, '');
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}

/** Seconds since 1970 as an ISO time. */
export const iso = (seconds: number) => new Date(seconds * 1000).toISOString();

/** The start of an id, enough to tell two apart. */
const SHORT_ID = 8;
export const short = (id: string) => id.slice(0, SHORT_ID);

const ISO_TIME = /^\d{4}-\d{2}-\d{2}T/;
const UUID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;
/** A word of the service's own, such as `waiting` or `not_yet`. */
const WORD = /^[a-z]+([_.][a-z]+)*$/;

/** One value of a fact, for people. Names stand for ids where the portal knows them. */
export function shown(value: unknown, names: Names, time: (iso: string) => string): string {
  if (value === null || value === undefined) return '—';
  if (typeof value === 'boolean') return value ? 'Yes' : 'No';
  if (Array.isArray(value)) return value.map((one) => shown(one, names, time)).join(', ') || '—';
  if (typeof value === 'object') return JSON.stringify(value);
  const text = String(value);
  if (ISO_TIME.test(text)) return time(text);
  const name = names.accounts[text] ? `@${names.accounts[text]}` : names.servers[text];
  if (name) return name;
  if (UUID.test(text)) return short(text);
  return WORD.test(text) ? words(text) : text;
}

/** Every id in the facts, to look up its name: which are accounts and which servers is not said. */
export function ids(facts: Fact[]): string[] {
  const found = facts.flatMap((fact) => Object.entries(fact).filter(([key]) => key !== 'id' && key !== 'link').map(([, value]) => value));
  return found.filter((value): value is string => typeof value === 'string' && UUID.test(value));
}
