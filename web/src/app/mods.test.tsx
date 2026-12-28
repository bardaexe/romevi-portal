// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Reporting and blocking server mods, against a stand-in API.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { ReactElement } from 'react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { ReportModPage } from '@/features/mods/pages/report-mod';
import { StaffModsPage } from '@/features/mods/pages/staff-mods';

const HASH = 'ab'.repeat(32);
const AT = '2026-12-28T10:00:00Z';
const report = { id: 'r1', name: 'Benches', sha256: HASH, page: 'https://github.com/some/benches', server: 'Vice Nights', reason: 'harmful', details: 'Asks for my password.', reporter: 'mara', created_at: AT, closed_at: null };
const block = { id: 'b1', kind: 'page', value: 'https://github.com/some/cars', name: 'Cars', why: 'The creator asked.', reason: 'The creator asked.', created_by: 'chief', created_at: AT, lifted_by: null, lifted_at: null, lift_reason: null };

let sent: { request: string; body: unknown }[] = [];

beforeEach(() => {
  sent = [];
  const answers: Record<string, unknown> = { 'GET /mods/reports/staff': [report], 'GET /mods/blocks': [block], 'GET /auth/me': { user: { id: 'u1', username: 'chief', roles: ['support'] } } };
  vi.stubGlobal(
    'fetch',
    vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      const request = `${init?.method ?? 'GET'} ${String(input).replace(/^\/api\/v1/, '')}`;
      if (request.startsWith('POST')) sent.push({ request, body: init?.body ? JSON.parse(String(init.body)) : null });
      return Promise.resolve(Response.json(answers[request] ?? { id: 'new' }));
    }),
  );
});
afterEach(cleanup);

function open(path: string, element: ReactElement) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const router = createMemoryRouter([{ path: '*', element }], { initialEntries: [path] });
  render(
    <QueryClientProvider client={client}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

it('a report fills the form, and the file is blocked by its hash with a reason', async () => {
  open('/staff/mods', <StaffModsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Block' }));
  const button = screen.getByRole<HTMLButtonElement>('button', { name: 'Block on every server' });
  expect(button.disabled).toBe(true);
  fireEvent.change(screen.getByLabelText('What players and server owners read'), { target: { value: 'It steals passwords.' } });
  fireEvent.change(screen.getByLabelText('Reason for the staff'), { target: { value: 'Seen by two of us.' } });
  fireEvent.click(button);
  await waitFor(() => expect(sent).toEqual([{ request: 'POST /mods/blocks', body: { kind: 'file', value: HASH, name: 'Benches', why: 'It steals passwords.', reason: 'Seen by two of us.' } }]));
});

it('a block is lifted only with a reason', async () => {
  open('/staff/mods', <StaffModsPage />);
  fireEvent.click(await screen.findByRole('button', { name: 'Unblock' }));
  const confirm = (await screen.findByText('Unblock Cars?')).closest('[role=alertdialog]')!;
  const button = [...confirm.querySelectorAll('button')].find((one) => one.textContent === 'Unblock')!;
  expect(button.disabled).toBe(true);
  fireEvent.change(screen.getByLabelText('Why'), { target: { value: 'They agreed.' } });
  fireEvent.click(button);
  await waitFor(() => expect(sent).toEqual([{ request: 'POST /mods/blocks/b1/lift', body: { reason: 'They agreed.' } }]));
});

it('the report page takes over what the launcher knows', async () => {
  open(`/report-mod?name=Benches&sha256=${HASH}&server=Vice%20Nights`, <ReportModPage />);
  fireEvent.click(screen.getByLabelText('It uses work without permission'));
  fireEvent.click(screen.getByRole('button', { name: 'Send the report' }));
  expect(await screen.findByRole('status')).toBeTruthy();
  expect(sent).toEqual([{ request: 'POST /mods/reports', body: { name: 'Benches', sha256: HASH, server: 'Vice Nights', reason: 'rights', details: '' } }]);
});
