// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Every page renders from the routes against a stand-in API: a page that fails to load,
// throws, or asks the API for something it no longer answers shows up here.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { routes } from './router';

// The animated numbers are a custom element jsdom cannot run: plain numbers stand in.
vi.mock('@number-flow/react', () => ({ default: ({ value }: { value: number }) => <span>{value}</span> }));

const user = {
  id: 'u1',
  username: 'dorb',
  email: 'dorb@example.com',
  email_verified_at: '2026-01-01T00:00:00Z',
  nickname: 'Dor',
  roles: ['admin'],
  has_password: true,
  created_at: '2026-01-01T00:00:00Z',
  avatar_url: null,
  about: 'Hello there.',
  privacy: { show_about: 'everyone', show_servers: 'everyone', show_assets: 'friends', friend_requests: 'everyone', messages: 'friends' },
  guard_reviewer: false,
};
const server = {
  id: 's1',
  name: 'Vice Nights',
  description: 'Roleplay by the beach.',
  tags: ['roleplay'],
  region: 'DE',
  details: [{ label: 'Discord', value: 'https://discord.gg/abc' }],
  icon_url: null,
  banner_url: null,
  listed: true,
  license_prefix: 'romevi_lk_abc…',
  license_rotated_at: '2026-01-01T00:00:00Z',
  upvotes: 3,
  created_at: '2026-01-01T00:00:00Z',
  online: true,
  relayed: false,
  address: '203.0.113.5',
  port: 46060,
  players: 4,
  max_players: 32,
  hostname: 'Vice Nights',
  game_mode: 'roleplay',
  version: '12',
  started_at: '2026-01-01T00:00:00Z',
  heartbeat_at: '2026-01-01T00:00:00Z',
  reachable: true,
  reachable_at: '2026-01-01T00:00:00Z',
  probe_error: null,
  key: null,
};
const listing = { ...server, owner: 'Dor', owner_id: 'u1', online_since: '2026-01-01T00:00:00Z', key: null, whitelisted: true };
const asset = { id: 'a1', name: 'bank-heist', description: 'Heists.', created_at: '2026-01-01T00:00:00Z', updated_at: '2026-01-01T00:00:00Z', latest_version: 2, server_ids: ['s1'] };
const version = { id: 'v2', version: 2, label: '1.2.0', notes: 'Faster.', withdrawn_at: null, size: 2048, sha256: 'ab'.repeat(32), files: [{ path: 'manifest.lua', size: 100 }], created_at: '2026-01-01T00:00:00Z' };
const ticket = { id: 't1', number: 7, subject: 'Server will not start', category: 'server', status: 'open', username: 'dorb', created_at: '2026-01-01T00:00:00Z', updated_at: '2026-01-01T00:00:00Z' };
const friend = { id: 'u2', username: 'mara', nickname: 'Mara', avatar_url: null, online: true, playing: true, server: { id: 's1', name: 'Vice Nights', icon_url: null } };

/** What the stand-in API answers, by method and path (with its query). */
const ANSWERS: Record<string, unknown> = {
  'GET /auth/me': { user },
  // An anti-cheat service with nothing to decide.
  'GET /admin/guard/status': { configured: true, connected: true, service: { waves_stopped: false } },
  'GET /admin/guard/cases?state=open': [],
  'GET /admin/guard/appeals': [],
  'GET /admin/guard/reviewers': [],
  'GET /admin/guard/pending': [],
  'GET /admin/guard/waves': [],
  'GET /admin/guard/audit': [],
  'GET /account/standing': { bans: [], appeals: [] },
  'GET /friends': { friends: [friend], incoming: [{ id: 'u3', username: 'kai', nickname: 'Kai', avatar_url: null }], outgoing: [], blocked: [] },
  'GET /servers': [server],
  'GET /servers/s1': server,
  'GET /servers/shared': [{ id: 's9', name: 'Harbour Row', owner: 'mara', rights: ['view'], online: true }],
  'GET /servers/s1/panel': { id: 's1', name: 'Vice Nights', owner: true, rights: ['view'], server: null, keeper: null },
  'GET /servers/s1/panel/figures?days=1': [],
  'GET /servers/s1/panel/log': [],
  'GET /assets': [asset],
  'GET /assets/a1': { ...asset, versions: [version] },
  'GET /quotas': { limits: { servers: 10, upload_bytes: 67_108_864 }, usage: { servers: 1, assets: 1, asset_bytes: 2048, online_servers: 1 } },
  'GET /public/stats': { servers: 1, players: 4 },
  'GET /public/servers?limit=500': { total: 1, servers: [listing] },
  'GET /public/servers/s1/page': { ...listing, peak_24h: 9, banner_url: null },
  'GET /downloads': [{ id: 'r1', product: 'launcher', channel: 'release', platform: 'windows', version: '1.4.0', file_name: 'ROMEVI-Setup.exe', size: 1_048_576, sha256: 'cd'.repeat(32), notes: '', published_at: '2026-01-01T00:00:00Z' }, { id: 'r2', product: 'mod', channel: 'release', platform: 'windows', version: '1.0.0', file_name: 'romevi-mod-windows.zip', size: 1_048_576, sha256: 'cd'.repeat(32), notes: '', published_at: '2026-01-01T00:00:00Z' }],
  'GET /support/tickets': [ticket],
  'GET /support/tickets/t1': { ...ticket, messages: [{ id: 'm1', staff: false, author: 'dorb', body: 'It stops at start.', created_at: '2026-01-01T00:00:00Z' }] },
  'GET /support/staff/tickets?status=open': [ticket],
  'GET /reports/staff': [{ id: 'p1', reason: 'cheating', details: 'Flies.', reporter: 'kai', kind: 'player', target_id: 'u2', target_name: 'mara', created_at: '2026-01-01T00:00:00Z', closed_at: null }],
  'GET /mods/reports/staff': [],
  'GET /mods/blocks': [],
  'GET /mods/sign-in': null,
  'GET /mods/vicemods': { on: false },
  'GET /admin/guard/lists': [
    { name: 'a-list', title: 'A list', text: 'What it is for.', fields: [{ name: 'one', label: 'One' }], entries: [{ key: 'k', title: 'An entry', text: 'Its text', added_at: '2026-01-01T00:00:00Z' }] },
  ],
  'GET /admin/guard/accounts/u2/stored': {
    plays: [{ from: '2026-01-01T00:00:00Z', to: '2026-01-01T01:00:00Z', platform: 'windows', level: 'unattested', pc_check: { reason: 'secure_boot_off', windows: { tpm: 2, secure_boot: false }, tpm_maker: null } }],
    plays_kept_days: 30,
    join_tickets: { count: 0, first: null, last: null, kept_days: 30 },
    addresses: { count: 0, first: null, last: null, kept_days: 30 },
    pcs: { count: 1, first: '2026-01-01T00:00:00Z', last: '2026-01-01T00:00:00Z', kept_days: 365 },
    identifiers: 5,
    passes: [],
    passes_kept_days: 365,
    bans: [],
    appeals: [],
  },
  'GET /admin/guard/collecting': { pc_check: false, identifiers: false, privacy_text: null },
  'GET /admin/users': [{ id: 'u2', username: 'mara', email: null, nickname: 'Mara', roles: [], disabled: false, servers: 0, avatar_url: null, created_at: '2026-01-01T00:00:00Z' }],
  'GET /account/sessions': [{ id: 'x1', created_at: '2026-01-01T00:00:00Z', last_seen_at: '2026-01-01T00:00:00Z', ip: '198.51.100.2', user_agent: 'Mozilla/5.0 (Windows NT 10.0) Chrome/140', current: true }],
  'GET /account/launchers': [{ id: 'l1', device: 'DESKTOP-1', created_at: '2026-01-01T00:00:00Z', last_seen_at: '2026-01-01T00:00:00Z' }],
  'GET /bench/mine': [],
  'GET /account/profile-shares': [{ server_id: 's1', name: 'Vice Nights', fields: { about: 'shared', email: 'never' }, updated_at: '2026-01-01T00:00:00Z' }],
  'GET /users/mara': {
    id: 'u2',
    username: 'mara',
    nickname: 'Mara',
    avatar_url: null,
    joined: '2026-01-01T00:00:00Z',
    staff: false,
    about: 'Racing most nights.',
    servers: [],
    assets: null,
    relation: { me: false, friend: 'friends', blocked: false, can_request: false, can_message: true },
  },
};

/** Whether the window counts as wide (every min-width query matches). */
let wide = true;

/** Paths asked for that the stand-in does not know: each page test expects none. */
let unknown: string[] = [];

function respond(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const path = String(input).replace(/^\/api\/v1/, '');
  const key = `${init?.method ?? 'GET'} ${path}`;
  // Messages are off in the stand-in (as when the portal has no Stream keys).
  if (key === 'GET /chat/token') return Promise.resolve(Response.json({ error: { code: 'unavailable', message: 'off' } }, { status: 503 }));
  if (!(key in ANSWERS)) {
    unknown.push(key);
    return Promise.resolve(Response.json({ error: { code: 'not_found', message: 'not found' } }, { status: 404 }));
  }
  return Promise.resolve(Response.json(ANSWERS[key]));
}

beforeAll(() => {
  vi.stubGlobal('fetch', vi.fn(respond));
  // jsdom has neither; the shell and the server list ask for them.
  // Wide unless a test says otherwise: the friends list sits beside the page from 1280 px.
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: wide && query.includes('min-width'), media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {} }));
  vi.stubGlobal(
    'ResizeObserver',
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  window.scrollTo = () => {};
});

afterEach(() => {
  cleanup();
  user.roles = ['admin'];
  unknown = [];
  wide = true;
});

function open(path: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

const PAGES: [string, string | RegExp, number?][] = [
  ['/', 'Hey, Dor'],
  ['/servers', 'Servers'],
  ['/servers/s1', 'Vice Nights'],
  ['/servers/s1/panel', 'Vice Nights'],
  ['/assets', 'Assets'],
  ['/assets/a1', 'bank-heist'],
  ['/browse', 'Server list'],
  ['/browse/s1', 'Vice Nights'],
  ['/downloads', 'Downloads'],
  ['/support', 'Support'],
  ['/support/t1', 'Server will not start'],
  ['/profile', 'Profile'],
  ['/account', 'Account'],
  ['/u/mara', /Mara/],
  ['/staff/tickets', 'Support queue'],
  ['/staff/reports', 'Reports'],
  ['/staff/mods', 'Server mods'],
  ['/report-mod', 'Report a mod'],
  ['/admin/users', 'Users'],
  ['/bans', 'Bans and appeals'],
  ['/staff/bans', 'Bans'],
  ['/staff/bans/appeals', 'Bans'],
  ['/staff/bans/waves', 'Bans'],
  ['/staff/bans/reviewers', 'Bans'],
  ['/staff/bans/record', 'Bans'],
  ['/admin/anti-cheat', 'Anti-cheat'],
  ['/admin/users/u2/stored', 'What is stored'],
  ['/privacy', 'Privacy'],
  ['/licenses', 'Licenses and credits'],
  ['/nowhere', 'Nothing here', 3],
];

describe('every page renders', () => {
  for (const [path, heading, level = 1] of PAGES) {
    it(path, async () => {
      open(path);
      expect(await screen.findByRole('heading', { level, name: heading }, { timeout: 5000 })).toBeTruthy();
      expect(unknown).toEqual([]);
    });
  }
});

describe('hosted assets are for developers', () => {
  it('a developer sees them in the navigation', async () => {
    open('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Hey, Dor' }, { timeout: 5000 })).toBeTruthy();
    expect((await screen.findAllByRole('link', { name: 'Assets' })).length).toBeGreaterThan(0);
  });

  it('anyone else gets no entry and the not-found page', async () => {
    user.roles = [];
    open('/');
    expect(await screen.findByRole('heading', { level: 1, name: 'Hey, Dor' }, { timeout: 5000 })).toBeTruthy();
    expect(screen.queryByRole('link', { name: 'Assets' })).toBeNull();
    expect(screen.queryByText('Protected assets')).toBeNull();
    cleanup();
    open('/assets');
    expect(await screen.findByRole('heading', { level: 3, name: 'Nothing here' }, { timeout: 5000 })).toBeTruthy();
    expect(unknown).toEqual([]);
  });
});

describe('an uploaded version', () => {
  const NOTE = /build 14 and older can’t read manifest\.toml/;
  const { files } = version;
  afterEach(() => {
    version.files = files;
  });

  it('says that older servers cannot read it when it has only manifest.toml', async () => {
    version.files = [{ path: 'manifest.toml', size: 100 }];
    open('/assets/a1');
    expect(await screen.findByText(NOTE, {}, { timeout: 5000 })).toBeTruthy();
  });

  it('says nothing when manifest.lua is there for them', async () => {
    version.files = [{ path: 'manifest.lua', size: 100 }, { path: 'manifest.toml', size: 100 }];
    open('/assets/a1');
    expect(await screen.findByText('manifest.toml', {}, { timeout: 5000 })).toBeTruthy();
    expect(screen.queryByText(NOTE)).toBeNull();
  });
});

describe('downloads', () => {
  it('has romevi.dll for other launchers under an address that stays', async () => {
    open('/downloads');
    const link = await screen.findByRole('link', { name: 'romevi.dll' }, { timeout: 5000 });
    expect(link.getAttribute('href')).toBe('/api/v1/downloads/romevi.dll');
  });
});

describe('removed pages', () => {
  it('sends /subscription to the overview', async () => {
    open('/subscription');
    expect(await screen.findByRole('heading', { level: 1, name: 'Hey, Dor' }, { timeout: 5000 })).toBeTruthy();
    expect(unknown).toEqual([]);
  });
});

describe('the shell', () => {
  it('lists friends and their requests beside the page', async () => {
    open('/browse');
    expect(await screen.findByRole('heading', { level: 1, name: 'Server list' })).toBeTruthy();
    // The rail lists who plays, and the request waiting for an answer.
    expect(await screen.findByRole('region', { name: 'Playing now' }, { timeout: 5000 })).toBeTruthy();
    expect(await screen.findByRole('button', { name: 'Accept Kai' })).toBeTruthy();
  });

  it('opens the friends list from its button on narrower screens', async () => {
    wide = false;
    open('/browse');
    expect(await screen.findByRole('heading', { level: 1, name: 'Server list' })).toBeTruthy();
    // No rail: the list is not made until it is opened.
    expect(screen.queryByRole('region', { name: 'Playing now' })).toBeNull();
    const button = (await screen.findAllByRole('button', { name: 'Friends, 1 request' }))[0]!;
    fireEvent.click(button);
    expect(await screen.findByRole('region', { name: 'Playing now' }, { timeout: 5000 })).toBeTruthy();
    expect(await screen.findByRole('button', { name: 'Accept Kai' })).toBeTruthy();
  });

  it('signs out people with no session', async () => {
    ANSWERS['GET /auth/me'] = { user: null };
    try {
      open('/servers');
      expect(await screen.findByRole('heading', { level: 1, name: 'Sign in' })).toBeTruthy();
    } finally {
      ANSWERS['GET /auth/me'] = { user };
    }
  });
});

describe('without an account', () => {
  beforeEach(() => {
    ANSWERS['GET /auth/me'] = { user: null };
  });
  afterEach(() => {
    ANSWERS['GET /auth/me'] = { user };
  });

  it('shows the server list, and names neither the owner nor an address', async () => {
    open('/browse');
    expect(await screen.findByRole('heading', { level: 1, name: 'Server list' })).toBeTruthy();
    expect(screen.getByRole('link', { name: 'Sign in' }).getAttribute('href')).toBe('/login?next=%2Fbrowse');
    expect(screen.queryByRole('link', { name: 'Dor' })).toBeNull();
    expect(document.body.textContent).not.toContain('203.0.113.5');
    expect(document.title).toBe('GTA VI multiplayer servers: live list · ROME VI');
    expect(unknown).toEqual([]);
  });

  it("shows a server's page without its owner, its address or the report form", async () => {
    open('/browse/s1');
    expect(await screen.findByRole('heading', { level: 1, name: 'Vice Nights' }, { timeout: 5000 })).toBeTruthy();
    expect(screen.queryByRole('link', { name: 'Dor' })).toBeNull();
    expect(document.body.textContent).not.toContain('203.0.113.5');
    expect(screen.getByRole('link', { name: 'Report' }).getAttribute('href')).toBe('/login?next=%2Fbrowse%2Fs1');
    expect(unknown).toEqual([]);
  });

  it('shows the downloads', async () => {
    open('/downloads');
    expect(await screen.findByRole('heading', { level: 1, name: 'Downloads' }, { timeout: 5000 })).toBeTruthy();
    expect(await screen.findByRole('button', { name: /ROMEVI-Setup\.exe/ })).toBeTruthy();
    expect(unknown).toEqual([]);
  });

  it('says so when a page does not exist', async () => {
    open('/nowhere');
    expect(await screen.findByRole('heading', { level: 3, name: 'Nothing here' }, { timeout: 5000 })).toBeTruthy();
  });

  for (const path of ['/', '/servers', '/account', '/profile', '/support', '/u/mara', '/assets', '/staff/tickets', '/admin/users']) {
    it(`asks to sign in for ${path}`, async () => {
      open(path);
      expect(await screen.findByRole('heading', { level: 1, name: 'Sign in' }, { timeout: 5000 })).toBeTruthy();
    });
  }
});
