// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Agreeing to the terms: at sign-up, and later for an account that has not.
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RegisterPage } from '@/features/session/pages/register';
import { TermsPrompt, type User } from '@/features/session';
import { TERMS_VERSION } from '@/lib/terms';
import apiTerms from '../../../crates/api/src/identity/terms.rs?raw';

/** What was sent to the API: method, path and body. */
let sent: { request: string; body: unknown }[] = [];

function respond(input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const path = String(input).replace(/^\/api\/v1/, '');
  if (path.startsWith('/auth/availability')) return Promise.resolve(Response.json({ username: true, email: true }));
  sent.push({ request: `${init?.method ?? 'GET'} ${path}`, body: init?.body ? JSON.parse(String(init.body)) : null });
  if (path === '/account/terms') return Promise.resolve(new Response(null, { status: 204 }));
  return Promise.resolve(Response.json({ user: null }));
}

beforeEach(() => {
  sent = [];
  localStorage.clear();
  vi.stubGlobal('fetch', vi.fn(respond));
});
afterEach(cleanup);

const user = { id: 'u1', username: 'mara', terms_due: true } as User;

/** The page a prompt is over, with the account asked about. */
function open(path: string, element = <TermsPrompt user={user} />) {
  const router = createMemoryRouter([{ path: '*', element }], { initialEntries: [path] });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return router;
}

const box = () => screen.getByRole('checkbox', { name: 'I agree to the Terms' });
const button = (name: string) => screen.getByRole<HTMLButtonElement>('button', { name });

it('the page and the API name the same version', () => {
  expect(apiTerms).toMatch(new RegExp(`macro_rules! terms_version \\{\\s*\\(\\) => \\{\\s*${TERMS_VERSION}\\s*\\}`));
});

it('sign-up needs a box that is not ticked beforehand, and sends the version', async () => {
  open('/register', <RegisterPage />);
  fireEvent.change(screen.getByLabelText(/^Username/), { target: { value: 'mara' } });
  fireEvent.change(screen.getByLabelText(/^Email/), { target: { value: 'mara@example.com' } });
  fireEvent.change(screen.getByLabelText(/^Password/), { target: { value: 'a long enough password' } });
  fireEvent.click(screen.getByRole('checkbox', { name: 'I am 18 or older' }));
  expect(box().getAttribute('aria-checked')).toBe('false');
  fireEvent.click(button('Create account'));
  expect(await screen.findByText(/Agree to the terms to sign up/)).toBeTruthy();
  expect(sent).toEqual([]);

  fireEvent.click(box());
  fireEvent.click(button('Create account'));
  await waitFor(() => expect(sent).toHaveLength(1));
  expect(sent[0]).toMatchObject({ request: 'POST /auth/register', body: { username: 'mara', adult: true, terms: TERMS_VERSION } });
});

it('an account that has not agreed is asked, and agrees only by ticking the box', async () => {
  open('/');
  expect(await screen.findByRole('dialog', { name: 'The terms of ROME VI' })).toBeTruthy();
  expect(button('Continue').disabled).toBe(true);
  fireEvent.click(box());
  fireEvent.click(button('Continue'));
  await waitFor(() => expect(sent).toEqual([{ request: 'POST /account/terms', body: { version: TERMS_VERSION } }]));
});

it('is asked once: not again after Not now', async () => {
  open('/');
  await screen.findByRole('dialog');
  fireEvent.click(button('Not now'));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  cleanup();
  open('/browse');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(sent).toEqual([]);
});

it.each(['/servers', '/servers/s1'])('needs the answer at %s, every time', async (path) => {
  localStorage.setItem('romevi.terms-asked.u1', String(TERMS_VERSION));
  const router = open(path);
  await screen.findByRole('dialog');
  fireEvent.click(button('Not now'));
  await waitFor(() => expect(router.state.location.pathname).toBe('/'));
});

it('leaves an account that agreed alone', () => {
  open('/servers', <TermsPrompt user={{ ...user, terms_due: false }} />);
  expect(screen.queryByRole('dialog')).toBeNull();
});
