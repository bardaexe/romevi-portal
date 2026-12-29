// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/** The API's paths the website's proxy passes on. */
const PASSED = /^\/(?:api\/[A-Za-z0-9._~\-/%]*|\.well-known\/oauth-authorization-server)$/;

/**
 * The path the proxy asks the API for (`path` comes without its first slash), or null when it is
 * not one it passes on. Only a path that already has its final form is: every check then sees the
 * same path as the API.
 */
export function proxiedPath(path: string): string | null {
  const asked = `/${path}`;
  if (!PASSED.test(asked)) return null;
  return new URL(asked, 'https://api.invalid').pathname === asked ? asked : null;
}
