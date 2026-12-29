// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import { proxiedPath } from '../../shared/proxied-path';

describe('the path the website asks the API for', () => {
  it('is the browser’s own', () => {
    for (const path of ['api/v1/auth/login', 'api/v1/public/servers/01a2b80c/pictures/banner/a%20b', '.well-known/oauth-authorization-server']) {
      expect(proxiedPath(path)).toBe(`/${path}`);
    }
  });

  it('has its final form already', () => {
    for (const path of ['api/v1/./auth/login', 'api/v1/x/../auth/login', 'api/v1/%2e/auth/login', 'api/v1/x/%2E%2e/auth/login', 'api/..']) {
      expect(proxiedPath(path)).toBeNull();
    }
  });

  it('is the API’s', () => {
    for (const path of ['', 'health', '/api.example.com/x', 'api/v1/x?y', 'api/v1/x#y', 'api\\v1']) expect(proxiedPath(path)).toBeNull();
  });
});
