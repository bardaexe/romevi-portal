// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The forms Vercel BotID guards (bots can't sign up, sign in, or flood mail and support). The
// page marks these requests (`initBotId` in main.tsx) and the website's proxy checks them
// (`api/forward.ts`) before they reach the API. Paths are what the browser calls.
export const PROTECTED_ROUTES: { path: string; method: string }[] = [
  { path: '/api/v1/auth/register', method: 'POST' },
  { path: '/api/v1/auth/login', method: 'POST' },
  { path: '/api/v1/auth/password/forgot', method: 'POST' },
  { path: '/api/v1/auth/password/reset', method: 'POST' },
  { path: '/api/v1/auth/email/resend', method: 'POST' },
  { path: '/api/v1/support/tickets', method: 'POST' },
];

export function isProtected(method: string, path: string): boolean {
  return PROTECTED_ROUTES.some((route) => route.method === method.toUpperCase() && route.path === path);
}
