// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// vercel.json lists the website's pages (any other address answers 404), and which of them stay
// out of search results. The router is what it has to agree with.
import type { RouteObject } from 'react-router';
import { describe, expect, it } from 'vitest';
import vercel from '../../vercel.json';
import { PUBLIC_PAGES } from '../../shared/public-pages';
import { routes } from './router';

const ID = '01a2b80c-7338-73fa-8a70-55ec6801fe9c';

/** Vercel's address patterns, as far as vercel.json uses them. */
function matches(source: string, path: string) {
  const pattern = source
    .replace(/:\w+\(([^()]*)\)/g, '(?:$1)')
    .replace(/\/:\w+\*/g, '(?:/.*)?')
    .replace(/\/:\w+\+/g, '/.+')
    .replace(/(?<!\?):\w+/g, '[^/]+');
  return new RegExp(`^${pattern}/?$`).test(path);
}

function paths(list: RouteObject[]): string[] {
  return list.flatMap((route) => [...(route.path && route.path !== '*' ? [route.path.replace(/:\w+/g, ID)] : []), ...paths(route.children ?? [])]);
}

const page = (path: string) => vercel.rewrites.find((rewrite) => matches(rewrite.source, path))?.destination;
const hidden = (path: string) => vercel.headers.some((rule) => matches(rule.source, path) && rule.headers.some((header) => header.key === 'X-Robots-Tag' && header.value === 'noindex'));

describe('addresses', () => {
  const open: string[] = [...Object.values(PUBLIC_PAGES).map((entry) => entry.path), `/browse/${ID}`];

  for (const path of paths(routes)) {
    it(`${path} is served, and ${open.includes(path) ? 'may be found' : 'stays out of search results'}`, () => {
      // The website's root is the built index.html itself.
      if (path !== '/') expect(page(path)).toBeTruthy();
      expect(hidden(path)).toBe(!open.includes(path));
    });
  }

  it('an address nobody has made is not found', () => {
    for (const path of ['/nowhere', '/browse/x/y', '/assets/index-old.js', '/llms.txt']) expect(page(path)).toBeUndefined();
  });

  it("the API's answers are no search results", () => {
    expect(hidden('/api/v1/public/servers')).toBe(true);
  });
});
