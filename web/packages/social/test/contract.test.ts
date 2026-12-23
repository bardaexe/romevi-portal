// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What a host takes from the package besides components: its messages and the styles it expects.
import { english, englishText, translator } from '@romevi/social';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import styles from '../styles.json';

const SOURCE = join(import.meta.dirname, '../src');
const PORTAL_STYLES = join(import.meta.dirname, '../../../src/index.css');

function read(folder: string): string {
  return readdirSync(folder)
    .map((name) => join(folder, name))
    .map((path) => (statSync(path).isDirectory() ? read(path) : path.endsWith('messages.ts') ? '' : readFileSync(path, 'utf8')))
    .join('\n');
}

const keys = (messages: object, at = ''): string[] => Object.entries(messages).flatMap(([name, message]) => (typeof message === 'string' || 'other' in message ? [at + name] : keys(message as object, `${at}${name}.`)));

it('fills in values and picks the form a language needs', () => {
  expect(englishText('chat.people', { count: 1 })).toBe('1 person');
  expect(englishText('chat.people', { count: 3 })).toBe('3 people');
  expect(englishText('chat.said', { name: '{text}', text: 'hi' })).toBe('{text}: hi');
  const polish = translator('pl', { chat: { people: { one: '{count} osoba', few: '{count} osoby', other: '{count} osób' } } });
  expect([1, 3, 5].map((count) => polish('chat.people', { count }))).toEqual(['1 osoba', '3 osoby', '5 osób']);
  expect(polish('friends.title')).toBe('Friends');
});

/** For the host's own page header above `Support`. */
const FOR_HOSTS = ['support.text'];

it('brings only packages whose licence goes with the launcher\'s', () => {
  const { dependencies, peerDependencies } = JSON.parse(readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'));
  const declared = Object.keys({ ...dependencies, ...peerDependencies });
  const imported = [...read(SOURCE).matchAll(/(?:from |import\()'([^'.][^']*)'/g)].map(([, name]) => name!.split('/').slice(0, name!.startsWith('@') ? 2 : 1).join('/'));
  expect([...new Set(imported)].filter((name) => !declared.includes(name))).toEqual([]);
  // Stream's client is under Stream's own terms: a host that may carry it passes it in.
  expect(declared.filter((name) => name.includes('stream'))).toEqual([]);
});

it('has no message that nothing shows', () => {
  const source = read(SOURCE);
  expect(keys(english).filter((key) => !source.includes(`'${key}'`) && !FOR_HOSTS.includes(key))).toEqual([]);
});

it('names every style it takes from its host, and the portal has them', () => {
  const source = read(SOURCE);
  const portal = readFileSync(PORTAL_STYLES, 'utf8');
  expect(styles.tokens.filter((token) => !portal.includes(`${token}:`))).toEqual([]);
  expect(styles.utilities.filter((utility) => !portal.includes(`@utility ${utility} {`))).toEqual([]);
  // A colour or utility of the portal's the package began to use must be in the list too.
  const colours = [...portal.matchAll(/(--color-([\w-]+)):/g)].filter(([, , name]) => new RegExp(`(?<![\\w-])(?:bg|text|border|ring|divide|fill)-${name}(?![\\w-])`).test(source)).map(([, token]) => token);
  const utilities = [...portal.matchAll(/@utility ([\w-]+) \{/g)].map(([, name]) => name!).filter((name) => new RegExp(`(?<![\\w-])${name}(?![\\w-])`).test(source));
  expect(colours.filter((token) => !styles.tokens.includes(token!))).toEqual([]);
  expect(utilities.filter((name) => !styles.utilities.includes(name))).toEqual([]);
});
