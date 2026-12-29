// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import { together, troubles } from './attention';
import { keyed } from './components/chart';
import { barrier } from './context';
import { filled, sum } from './figures';
import { lasted, percent } from './format';
import type { Bucket, Line, Load, Overview, Resource } from './types';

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

it('names the resources that failed, then those short of memory, then the slow ones', () => {
  const one = (name: string, state: Resource['state'], micros: number | null) => ({ name, state, error: null, script_micros_per_second: micros }) as Resource;
  const load = { name: 'chat', memoryBytes: 95, memoryLimitBytes: 100 } as Load;
  const resources = [one('heists', 'running', 61_000), one('chat', 'running', 900), one('shops', 'failed', null), one('old', 'stopped', 90_000)];
  expect(troubles({ resources, figures: { seconds: 2, resources: [load] } }).map(({ name, why }) => [name, why])).toEqual([
    ['shops', 'failed'],
    ['chat', 'memory'],
    ['heists', 'slow'],
  ]);
  expect(troubles({ resources: [one('chat', 'running', null)], figures: null })).toEqual([]);
});

it('puts log lines that say the same together', () => {
  const line = (message: string, at: string) => ({ message, at }) as Line;
  const found = together([line('a', '3'), line('b', '2'), line('a', '1')]);
  expect(found.map(({ line: { message, at }, times }) => [message, at, times])).toEqual([
    ['a', '3', 2],
    ['b', '2', 1],
  ]);
});

it('goes through a chart by the keys and stays in it', () => {
  // Nothing is picked at first: the way begins past the end.
  expect(keyed('ArrowLeft', 24, 24)).toBe(23);
  expect(keyed('ArrowRight', 23, 24)).toBe(23);
  expect(keyed('Home', 12, 24)).toBe(0);
  expect(keyed('End', 0, 24)).toBe(23);
  expect(keyed('PageDown', 50, 100)).toBe(40);
  expect(keyed('Tab', 5, 24)).toBeNull();
});
