// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import type { User } from '@/features/session';
import { areas, currentArea, matches } from './nav';

const person = (roles: User['roles']) => ({ roles }) as User;

describe('navigation', () => {
  it('shows staff areas by role', () => {
    expect(areas(person([])).map((area) => area.label)).toEqual(['Play', 'Manage', 'Account', 'Docs']);
    expect(areas(person(['support'])).at(-1)?.sections.map((section) => section.label)).toEqual(['Support queue', 'Reports', 'Server mods']);
    expect(areas(person(['admin'])).at(-1)?.sections.map((section) => section.label)).toEqual(['Support queue', 'Reports', 'Server mods', 'Users', 'Anti-cheat']);
  });
  it('shows bans to admins and reviewers, only while the anti-cheat service is connected', () => {
    const labels = (roles: User['roles'], bans: boolean) => areas(person(roles), { bans }).flatMap((area) => area.sections.map((section) => section.label));
    expect(labels(['admin'], true)).toContain('Bans');
    expect(labels(['admin'], false)).not.toContain('Bans');
    expect(labels(['support'], true)).not.toContain('Bans');
    const reviewer = { roles: [] as string[], guard_reviewer: true } as unknown as User;
    expect(areas(reviewer, { bans: true }).at(-1)?.sections.map((section) => section.label)).toEqual(['Bans']);
  });
  it('matches sections and their pages', () => {
    const list = areas(person([]));
    const overview = list[1]!.sections[0]!;
    expect(matches(overview, '/')).toBe(true);
    expect(matches(overview, '/servers')).toBe(false);
    expect(currentArea(list, '/servers/123').label).toBe('Manage');
    expect(currentArea(list, '/browse/abc').label).toBe('Play');
    expect(currentArea(list, '/u/someone').label).toBe('Account');
    expect(currentArea(list, '/nowhere').label).toBe('Play');
  });
});
