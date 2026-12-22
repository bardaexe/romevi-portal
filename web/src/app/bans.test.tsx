// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Bans and appeals, for players and staff, against a stand-in API.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import type { ReactElement } from 'react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Bans } from '@/features/account/components/bans';
import { BansPage } from '@/features/bans/pages/bans';
import { StaffAppealsPage } from '@/features/bans/pages/staff-appeals';
import { StaffCasePage } from '@/features/bans/pages/staff-case';
import { StaffCasesPage } from '@/features/bans/pages/staff-cases';
import { StaffReviewersPage } from '@/features/bans/pages/staff-reviewers';
import { StaffWavesPage } from '@/features/bans/pages/staff-waves';
import { next, shown, words } from '@/features/bans/words';
import type { Appeal } from '@/features/bans/api';

const id = (digit: string) => `${digit.repeat(8)}-${digit.repeat(4)}-4${digit.repeat(3)}-8${digit.repeat(3)}-${digit.repeat(12)}`;
const PLAYER = id('1');
const STAFF = id('2');
const OTHER = id('3');
const AT = '2027-01-05T10:00:00Z';

const appeal = (more: Partial<Appeal> = {}): Appeal => ({ id: id('a'), number: 1, ban_number: 7, round: 1, body: 'It was not me, I was at work.', created_at: AT, outcome: null, reply: null, decided_at: null, ...more });
const theCase = { id: id('c'), number: 4, account_id: PLAYER, code: 12, label: 'Made-up label', category: 'some_category', state: 'open', opened_at: AT, hold_until: null, decided_at: null, single_person: false, review_since: null };
const wave = { id: id('d'), number: 3, kind: 'manual', state: 'waiting', created_at: AT, run_at: null, started_by: STAFF, confirmed_by: null, finished_at: null, size_limit: 25, applied: 0, listed: 1 };

/** The API's answers by method and path; a number is an error status. */
let answers: Record<string, unknown> = {};
let sent: { request: string; body: unknown }[] = [];

function respond(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const request = `${init?.method ?? 'GET'} ${String(input).replace(/^\/api\/v1/, '')}`;
  if (init?.method && init.method !== 'GET' && !request.endsWith('/names')) sent.push({ request, body: init.body ? JSON.parse(String(init.body)) : null });
  const answer = answers[request];
  if (answer === undefined || typeof answer === 'number') {
    const status = typeof answer === 'number' ? answer : 503;
    return Promise.resolve(Response.json({ error: { code: 'guard_unavailable', message: 'the anti-cheat service is not available' } }, { status }));
  }
  return Promise.resolve(Response.json(answer));
}

beforeEach(() => {
  sent = [];
  answers = {
    'GET /admin/guard/status': { configured: true, connected: true, service: { waves_stopped: false } },
    'POST /admin/guard/names': { accounts: { [PLAYER]: 'mara', [STAFF]: 'chief' }, servers: {} },
    'GET /auth/me': { user: { id: STAFF, username: 'chief', roles: ['admin'], guard_reviewer: false } },
  };
  vi.stubGlobal('fetch', vi.fn(respond));
  Element.prototype.scrollIntoView = () => {};
});
afterEach(cleanup);

function open(path: string, route: string, element: ReactElement) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const router = createMemoryRouter([{ path: route, element }, { path: '*', element: null }], { initialEntries: [path] });
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

const button = (name: string | RegExp) => screen.getByRole<HTMLButtonElement>('button', { name });
const box = (name: string | RegExp) => screen.getByRole<HTMLInputElement>('textbox', { name });
const type = (field: HTMLElement, value: string) => fireEvent.change(field, { target: { value } });

it('says what may be done about a ban: once, and once more on new facts', () => {
  const answered = appeal({ decided_at: AT });
  expect(next([], 7)).toBe('appeal');
  expect(next([appeal()], 7)).toBe('waiting');
  expect(next([answered], 7)).toBe('new_facts');
  expect(next([answered, appeal({ round: 2, decided_at: AT })], 7)).toBe('done');
  expect(next([answered], 8)).toBe('appeal');
});

it('shows what the service sends with names for ids, whatever it is', () => {
  const names = { accounts: { [PLAYER]: 'mara' }, servers: { [OTHER]: 'Vice Nights' } };
  const time = () => 'then';
  const values = [true, null, PLAYER, OTHER, STAFF, AT, 3, 'not_yet'];
  expect(values.map((value) => shown(value, names, time))).toEqual(['Yes', '—', '@mara', 'Vice Nights', '22222222', 'then', '3', 'Not yet']);
  expect(words('single_person')).toBe('Single person');
});

it('a banned player sees why, and appeals with the case number', async () => {
  const ban = { number: 7, kind: 'global', server_id: null, reason: 'Unfair play.', since: AT, until: null };
  answers['GET /account/standing'] = { bans: [ban], appeals: [] };
  answers['POST /account/appeals'] = appeal();
  open('/bans?case=7', '/bans', <BansPage />);
  expect(await screen.findByText('Banned from every server')).toBeTruthy();
  expect(screen.getByText('Unfair play.')).toBeTruthy();
  expect(box('Case number').value).toBe('7');
  type(box('Your appeal'), 'Too short.');
  expect(button('Send appeal').disabled).toBe(true);
  type(box('Your appeal'), 'It was not me, I was at work.');
  answers['GET /account/standing'] = { bans: [ban], appeals: [appeal()] };
  fireEvent.click(button('Send appeal'));
  expect(await screen.findByText(/still being read/)).toBeTruthy();
  expect(sent).toEqual([{ request: 'POST /account/appeals', body: { ban: 7, body: 'It was not me, I was at work.', new_facts: false } }]);
});

it('someone refused for their PC types the number, and reads the answer', async () => {
  answers['GET /account/standing'] = { bans: [], appeals: [appeal({ outcome: 'split', reply: 'Welcome back.', decided_at: AT })] };
  answers['POST /account/appeals'] = 404;
  open('/bans', '/bans', <BansPage />);
  expect(await screen.findByText('Your account is not banned')).toBeTruthy();
  expect(screen.getByText('Your PC was taken out of the ban.')).toBeTruthy();
  expect(screen.getByText('Welcome back.')).toBeTruthy();
  type(box('Case number'), '7');
  expect(box('What is new')).toBeTruthy();
  type(box('Case number'), '99');
  type(box('Your appeal'), 'I bought this PC used last week.');
  fireEvent.click(button('Send appeal'));
  expect(await screen.findByText(/no ban from every server with this number/)).toBeTruthy();
});

it('without the service players see nothing on their account, and staff are told', async () => {
  open('/account', '/account', <Bans />);
  await waitFor(() => expect(fetch).toHaveBeenCalled());
  expect(document.body.textContent).toBe('');
  cleanup();
  answers['GET /admin/guard/status'] = { configured: false, connected: false, service: null };
  open('/staff/bans', '/staff/bans', <StaffCasesPage />);
  expect(await screen.findByText('No anti-cheat service')).toBeTruthy();
  expect(sent).toEqual([]);
});

it('a case is approved by a person, with a reason, and only when nothing is missing', async () => {
  const path = `/admin/guard/cases/${theCase.id}`;
  const detail = { case: theCase, evidence: [{ id: id('e'), some_column: 'some value', at: AT }], missing: ['another_day'], approvals: [] };
  answers[`GET ${path}`] = detail;
  open(`/staff/bans/cases/${theCase.id}`, '/staff/bans/cases/:id', <StaffCasePage />);
  expect(await screen.findByText(/Another day/)).toBeTruthy();
  expect((await screen.findByRole<HTMLButtonElement>('button', { name: 'Approve the ban' })).disabled).toBe(true);
  cleanup();
  answers[`GET ${path}`] = { ...detail, missing: [] };
  answers[`POST ${path}/approve`] = { case: theCase };
  open(`/staff/bans/cases/${theCase.id}`, '/staff/bans/cases/:id', <StaffCasePage />);
  // The names of what was found come from the service.
  expect(await screen.findByText(/Made-up label/)).toBeTruthy();
  expect(screen.getByRole('columnheader', { name: 'Some column' })).toBeTruthy();
  expect(await screen.findByText('@mara')).toBeTruthy();
  fireEvent.click(await screen.findByRole('button', { name: 'Approve the ban' }));
  const dialog = within(await screen.findByRole('alertdialog'));
  const approve = dialog.getByRole<HTMLButtonElement>('button', { name: 'Approve' });
  expect(approve.disabled).toBe(true);
  type(dialog.getByRole('textbox', { name: 'Why' }), 'Seen on two servers.');
  fireEvent.click(approve);
  await waitFor(() => expect(sent).toEqual([{ request: `POST ${path}/approve`, body: { note: 'Seen on two servers.' } }]));
});

it('an appeal about a PC can free the PC, not the banned account', async () => {
  const part = id('f');
  answers['GET /admin/guard/appeals'] = [{ ...appeal(), ban_id: id('b'), account_id: PLAYER }];
  answers[`GET /admin/guard/bans/${id('b')}`] = { id: id('b'), number: 7, account: OTHER, case: null, category: 'x', created_at: 1_800_000_000, lifted: false, identifiers: [{ id: part, link: id('9'), kind: 'some_part', removed_at: null }] };
  answers[`POST /admin/guard/appeals/${id('a')}/decide`] = { ok: true };
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Answer' }));
  expect(await screen.findByText(/This is not the banned account/)).toBeTruthy();
  expect(screen.getByRole<HTMLInputElement>('radio', { name: /Lift the ban/ }).disabled).toBe(true);
  fireEvent.click(screen.getByRole('radio', { name: /Free a PC/ }));
  type(box('Your answer'), 'Your PC is free.');
  expect(button('Send answer').disabled).toBe(true);
  fireEvent.click(await screen.findByRole('checkbox', { name: 'Take out Some part' }));
  fireEvent.click(button('Send answer'));
  await waitFor(() => expect(sent.at(-1)?.body).toEqual({ outcome: 'split', reply: 'Your PC is free.', identifiers: [part] }));
});

it('a wave is listed, looked at and confirmed; a large one needs its exact size', async () => {
  const large = { ...wave, listed: 30 };
  answers['GET /admin/guard/pending'] = [];
  answers['GET /admin/guard/waves'] = [large];
  answers[`GET /admin/guard/waves/${wave.id}`] = { wave: large, cases: [{ case_id: theCase.id, number: 4, account_id: PLAYER, category: 'x', outcome: 'listed', skip_reason: null }] };
  answers[`POST /admin/guard/waves/${wave.id}/confirm`] = { wave: large, cases: [] };
  open('/staff/bans/waves', '/staff/bans/waves', <StaffWavesPage />);
  expect(await screen.findByText('Wave 3: 30 bans')).toBeTruthy();
  expect(button('Start a wave now').disabled).toBe(true);
  fireEvent.click(button('Confirm'));
  const dialog = within(await screen.findByRole('alertdialog'));
  const place = dialog.getByRole<HTMLButtonElement>('button', { name: 'Place the bans' });
  expect(place.disabled).toBe(true);
  type(dialog.getByRole('textbox', { name: 'How many bans' }), '30');
  fireEvent.click(place);
  await waitFor(() => expect(sent).toEqual([{ request: `POST /admin/guard/waves/${wave.id}/confirm`, body: { accept_size: 30 } }]));
});

it('a reviewer prepares: reads and closes cases, but approves none and sees no waves', async () => {
  answers['GET /auth/me'] = { user: { id: STAFF, username: 'judge', roles: [], guard_reviewer: true } };
  const path = `/admin/guard/cases/${theCase.id}`;
  answers[`GET ${path}`] = { case: theCase, evidence: [], missing: [], approvals: [] };
  open(`/staff/bans/cases/${theCase.id}`, '/staff/bans/cases/:id', <StaffCasePage />);
  expect(await screen.findByText(/An admin approves/)).toBeTruthy();
  expect(button('Close without a ban')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Approve the ban' })).toBeNull();
  const tabs = within(screen.getByRole('navigation', { name: 'Bans' })).getAllByRole('link');
  expect(tabs.map((tab) => tab.textContent)).toEqual(['Cases', 'Appeals']);
});

it('answered appeals say who answered, and an older service that cannot tell shows none', async () => {
  const row = { ...appeal(), ban_id: id('b'), account_id: PLAYER, decided_by: null as string | null };
  answers['GET /admin/guard/appeals'] = [row];
  answers['GET /admin/guard/appeals?state=answered'] = [row];
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Answered' }));
  expect(await screen.findByText('No answered appeals here.')).toBeTruthy();
  cleanup();
  answers['GET /admin/guard/appeals?state=answered'] = [{ ...row, outcome: 'upheld', reply: 'We looked again.', decided_at: AT, decided_by: STAFF, decided_alone: true }];
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Answered' }));
  expect(await screen.findByText('We looked again.')).toBeTruthy();
  expect(screen.getByText(/nobody else could answer/)).toBeTruthy();
  expect(await screen.findByText('@chief')).toBeTruthy();
  expect(screen.getByText('The ban stays.')).toBeTruthy();
});

it('an admin chooses reviewers, after being asked, and removes them', async () => {
  answers['GET /admin/guard/reviewers'] = [{ id: STAFF, username: 'chief', reviewer: false, admin: true }, { id: OTHER, username: 'judge', reviewer: true, admin: false }];
  answers['GET /admin/users?q=ma'] = [{ id: PLAYER, username: 'mara', nickname: 'Mara', disabled: false }, { id: OTHER, username: 'judge', nickname: 'Judge', disabled: false }];
  answers[`PUT /admin/guard/reviewers/${PLAYER}`] = {};
  answers[`PUT /admin/guard/reviewers/${OTHER}`] = {};
  open('/staff/bans/reviewers', '/staff/bans/reviewers', <StaffReviewersPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Remove as reviewer' }));
  await waitFor(() => expect(sent).toEqual([{ request: `PUT /admin/guard/reviewers/${OTHER}`, body: { reviewer: false } }]));
  type(box('Search accounts'), 'ma');
  // Someone who is a reviewer already is not offered again.
  fireEvent.click(await screen.findByRole('button', { name: 'Make reviewer' }));
  expect(sent).toHaveLength(1);
  fireEvent.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Make reviewer' }));
  await waitFor(() => expect(sent.at(-1)).toEqual({ request: `PUT /admin/guard/reviewers/${PLAYER}`, body: { reviewer: true } }));
});

it('a reviewer turns an appeal down, but only prepares a lift, with a reason', async () => {
  answers['GET /auth/me'] = { user: { id: OTHER, username: 'judge', roles: [], guard_reviewer: true } };
  answers['GET /admin/guard/appeals'] = [{ ...appeal(), ban_id: id('b'), account_id: PLAYER, prepared: null }];
  answers[`GET /admin/guard/bans/${id('b')}`] = { id: id('b'), number: 7, account: PLAYER, case: null, category: 'x', created_at: AT, lifted: false, identifiers: [] };
  answers[`POST /admin/guard/appeals/${id('a')}/prepare`] = {};
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Answer' }));
  fireEvent.click(await screen.findByRole('radio', { name: /The ban stays/ }));
  type(box('Your answer'), 'Welcome back.');
  expect(button('Send answer').disabled).toBe(false);
  fireEvent.click(screen.getByRole('radio', { name: /Lift the ban/ }));
  const ask = button('Ask an admin to confirm');
  expect(ask.disabled).toBe(true);
  type(box('Why'), 'They were at work.');
  fireEvent.click(ask);
  await waitFor(() => expect(sent).toEqual([{ request: `POST /admin/guard/appeals/${id('a')}/prepare`, body: { outcome: 'lifted', reply: 'Welcome back.', identifiers: [], reason: 'They were at work.' } }]));
});

it('an admin sees what was prepared and confirms exactly that; the reviewer only waits', async () => {
  const prepared = { id: id('e'), outcome: 'split', reply: 'Welcome back.', identifiers: [id('4')], reason: 'A sold PC.', prepared_by: OTHER, prepared_at: AT };
  answers['GET /admin/guard/appeals'] = [{ ...appeal(), ban_id: id('b'), account_id: PLAYER, prepared }];
  const part = (digit: string, kind: string) => ({ id: id(digit), kind, removed_at: null });
  answers[`GET /admin/guard/bans/${id('b')}`] = { id: id('b'), number: 7, account: PLAYER, case: null, category: 'x', created_at: AT, lifted: false, identifiers: [part('4', 'made_up_part'), part('5', 'other_part')] };
  answers[`POST /admin/guard/appeals/${id('a')}/confirm`] = {};
  const ban = answers[`GET /admin/guard/bans/${id('b')}`];
  answers[`GET /admin/guard/bans/${id('b')}`] = 503;
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  // Not before they can see what leaves the ban.
  expect(await screen.findByText(/could not be loaded/)).toBeTruthy();
  expect((await screen.findByRole<HTMLButtonElement>('button', { name: 'Confirm' })).disabled).toBe(true);
  cleanup();
  answers[`GET /admin/guard/bans/${id('b')}`] = ban;
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  expect(await screen.findByText('A sold PC.')).toBeTruthy();
  expect((await screen.findByRole('link', { name: 'What is stored' })).getAttribute('href')).toBe(`/admin/users/${PLAYER}/stored`);
  expect(await screen.findByText('Made up part')).toBeTruthy();
  expect(screen.queryByText('Other part')).toBeNull();
  fireEvent.click(await screen.findByRole('button', { name: 'Confirm' }));
  await waitFor(() => expect(sent).toEqual([{ request: `POST /admin/guard/appeals/${id('a')}/confirm`, body: { prepared: id('e') } }]));
  cleanup();
  answers['GET /auth/me'] = { user: { id: OTHER, username: 'judge', roles: [], guard_reviewer: true } };
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  expect(await screen.findByText(/An admin confirms it/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Confirm' })).toBeNull();
  expect(screen.queryByRole('link', { name: 'What is stored' })).toBeNull();
});

it('an admin with nobody beside them is asked to name a reviewer', async () => {
  answers['GET /admin/guard/appeals'] = [];
  const chief = { id: STAFF, username: 'chief', reviewer: false, admin: true };
  answers['GET /admin/guard/reviewers'] = [chief];
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  expect((await screen.findByRole('link', { name: 'Name a reviewer' })).getAttribute('href')).toBe('/staff/bans/reviewers');
  cleanup();
  answers['GET /admin/guard/reviewers'] = [chief, { id: OTHER, username: 'judge', reviewer: true, admin: false }];
  open('/staff/bans/appeals', '/staff/bans/appeals', <StaffAppealsPage />);
  await waitFor(() => expect(fetch).toHaveBeenCalledWith('/api/v1/admin/guard/reviewers', expect.anything()));
  expect(await screen.findByText('No appeal waits for an answer.')).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Name a reviewer' })).toBeNull();
});
