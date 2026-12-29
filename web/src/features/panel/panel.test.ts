// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import { barrier } from './context';
import { filled, sum } from './figures';
import { lasted, percent } from './format';
import type { Bucket, Overview } from './types';

const part = { current: true, allowed: ['view', 'players'] as const, statistics: true, state: null };
const overview = (change: Partial<Overview>): Overview => ({ id: 's', name: 'n', owner: true, rights: ['view', 'players', 'power'], server: null, keeper: null, ...change });

describe('what keeps someone from a part of the panel', () => {
  const server = { ...part, allowed: [...part.allowed] };
  it('is their right first, then the link, then what the server allows', () => {
    expect(barrier(overview({ rights: ['view'], server }), 'players', false)).toBe('right');
    expect(barrier(overview({}), 'players', false)).toBe('away');
    expect(barrier(overview({ server: { ...server, current: false } }), 'players', false)).toBe('old');
    expect(barrier(overview({ server }), 'power', false)).toBe('forbidden');
    expect(barrier(overview({ server }), 'players', true)).toBeNull();
  });
  it('is the server being down only for what needs it', () => {
    expect(barrier(overview({ keeper: server }), 'players', true)).toBe('down');
    expect(barrier(overview({ keeper: server }), 'players', false)).toBeNull();
  });
});

describe('the statistics', () => {
  const now = Date.parse('2026-12-29T14:20:00Z');
  const bucket = (at: string, joined: number) => ({ at, joined }) as Bucket;
  it('have a place for every hour, those the server was down too', () => {
    const all = filled([bucket('2026-12-29T14:00:00Z', 3), bucket('2026-12-28T20:00:00Z', 4)], 1, now);
    expect(all).toHaveLength(24);
    expect(all.at(-1)?.joined).toBe(3);
    expect(all.at(-2)?.joined).toBe(0);
    expect(sum(all, (one) => one.joined)).toBe(7);
  });
  it('go by the day over a month', () => {
    const all = filled([bucket('2026-12-29T00:00:00Z', 3)], 30, now);
    expect(all).toHaveLength(30);
    expect(all.at(-1)?.joined).toBe(3);
  });
});

it('writes times and shares shortly', () => {
  expect([40, 125, 7200, 7320, 190_800].map(lasted)).toEqual(['40 s', '2 min', '2 h', '2 h 2 min', '2 d 5 h']);
  expect([0, 0.034, 0.5].map(percent)).toEqual(['0 %', '3.4 %', '50 %']);
});
