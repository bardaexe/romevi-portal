// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The server panel against a stand-in server: who sees which part, and that an order goes out as given.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PanelPage } from '@/features/panel/pages/panel';

const ALL = ['view', 'players', 'resources', 'console', 'settings', 'power', 'backups', 'setup'];
const state = {
  name: 'Vice Nights',
  players: 1,
  max_players: 32,
  uptime_seconds: 7200,
  build: 41,
  version: '1.0.2',
  protocol: 42,
  answer_ms: 0.4,
  script_share: 0.03,
  memory_bytes: 1_048_576,
  resources: 2,
  kept: true,
  restart: null,
  next_restart: null,
  has: ['console'],
};
const linked = { current: true, allowed: ALL, statistics: true, state };

let overview: Record<string, unknown>;
/** The orders given, in order. */
let orders: { kind: string; args: Record<string, unknown> }[];
const ANSWERS: Record<string, unknown> = {
  'players.list': { players: [{ id: 4, name: 'Kai <b>', profile: '9', account: null, admin: false, seconds: 60, reconnecting: false, loading: false }] },
  'players.one': { profile: '9', name: 'Kai <b>', account: 'a', first_seen: 1, last_seen: 2, playing: true, ban: null, notes: [], actions: [] },
  'players.kick': { said: 'done' },
  'console.search': { lines: [1, 2].map((second) => ({ at: `2026-12-29 14:00:0${second}`, level: 'error', topic: 'script', message: 'shops: it failed' })), more: false, days: [] },
  'resources.list': {
    figures: null,
    resources: [
      { name: 'shops', state: 'failed', error: 'line 42', from_portal: false, category: null, script_micros_per_second: null },
      { name: 'chat', state: 'running', error: null, from_portal: false, category: null, script_micros_per_second: 800 },
    ],
  },
};

beforeEach(() => {
  orders = [];
  overview = { id: 's1', name: 'Vice Nights', owner: true, rights: ALL, server: linked, keeper: null };
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  vi.stubGlobal('fetch', (input: string, init?: RequestInit) => {
    if (/\/panel\/(log|figures)/.test(input)) return Promise.resolve(Response.json([]));
    if (!input.endsWith('/orders')) return Promise.resolve(Response.json(input.endsWith('/panel') ? overview : { user: null }));
    const order = JSON.parse(String(init?.body)) as (typeof orders)[number];
    orders.push(order);
    const answer = ANSWERS[order.kind];
    return Promise.resolve(answer ? Response.json({ result: answer }) : Response.json({ error: { code: 'unavailable', message: 'Not here.' } }, { status: 409 }));
  });
});
afterEach(cleanup);

function open(part = '') {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const router = createMemoryRouter([{ path: '/servers/:id/panel', Component: PanelPage }], { initialEntries: [`/servers/s1/panel${part && `?part=${part}`}`] });
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

describe('the server panel', () => {
  it('shows a helper only their parts, and never the people', async () => {
    overview = { ...overview, owner: false, rights: ['view', 'players'] };
    open('people');
    expect(await screen.findByRole('button', { name: 'Players' })).toBeTruthy();
    for (const hidden of ['Console', 'Settings', 'People', 'Restart']) expect(screen.queryByRole('button', { name: hidden })).toBeNull();
  });

  it('says what to do about a server that is not connected, and asks it nothing', async () => {
    overview = { ...overview, server: null };
    open('players');
    expect(await screen.findByRole('heading', { name: 'Not connected' })).toBeTruthy();
    expect(orders).toEqual([]);
  });

  it('kicks the player picked, with the reason given; a name is only text', async () => {
    open('players');
    fireEvent.click(await screen.findByText('Kai <b>'));
    fireEvent.change(await screen.findByLabelText('Reason'), { target: { value: ' Ramming ' } });
    fireEvent.click(screen.getByRole('button', { name: 'Kick' }));
    await waitFor(() => expect(orders).toContainEqual({ kind: 'players.kick', args: { player: 4, reason: 'Ramming' } }));
  });

  it('shows on the overview what needs a look, and nothing about what does not', async () => {
    open();
    expect(await screen.findByText('Did not start')).toBeTruthy();
    expect(await screen.findByText(/2 times/)).toBeTruthy();
    for (const quiet of ['chat', 'Last actions', 'Last backup', 'Next restart']) expect(screen.queryByText(quiet)).toBeNull();
    expect(orders.map(({ kind }) => kind)).not.toContain('backups.list');
  });

  it('asks for nothing on the overview that the one who looks may not see', async () => {
    overview = { ...overview, owner: false, rights: ['view'] };
    open();
    expect(await screen.findByText('Server response time')).toBeTruthy();
    expect(orders).toEqual([]);
  });

  it('says what putting a backup back replaces, and asks once more before the restart', async () => {
    const name = '2026-12-28_04-00-00_scheduled';
    const backup = { name, made: 1_798_430_400, kind: 'scheduled', note: '', bytes: 2048 };
    const quiet = { running: null, reading: null, read: null, last: null, next: null, restore: null };
    const given = () => orders.filter(({ kind }) => kind !== 'backups.list');
    overview = { ...overview, server: { ...linked, state: { ...state, has: ['console', 'backups'] } } };
    ANSWERS['backups.restore'] = {};
    ANSWERS['power.restart'] = {};
    ANSWERS['backups.list'] = { backups: [backup], state: quiet };
    open('backups');
    fireEvent.click(await screen.findByRole('button', { name: 'Put it back' }));
    expect(await screen.findByText(/has to restart.*What happened since is lost/)).toBeTruthy();
    expect(given()).toEqual([]);
    ANSWERS['backups.list'] = { backups: [backup], state: { ...quiet, restore: name } };
    fireEvent.click(screen.getByRole('button', { name: 'Check it first' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Restart and put it back' }));
    expect(await screen.findByText(/Everything that happened on the server since is lost.*1 playing now/)).toBeTruthy();
    expect(given()).toEqual([{ kind: 'backups.restore', args: { name } }]);
    fireEvent.click(screen.getByRole('button', { name: 'Restart' }));
    await waitFor(() => expect(given()).toContainEqual({ kind: 'power.restart', args: { seconds: 60, reason: '' } }));
  });

  it('says that a part is missing in this build instead of inventing it', async () => {
    open('backups');
    expect(await screen.findByRole('heading', { name: 'Not in this build' })).toBeTruthy();
    expect(orders).toEqual([]);
  });
});
