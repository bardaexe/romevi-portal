// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { hasRole, reviewsBans, usesAssets, type User } from '@/features/session';

/*
 * The portal's navigation, in one place. Every way of moving around is drawn from this list:
 * the areas across the top bar (wide screens), the current area's sidebar, and the phone and
 * tablet menu, which lists every area with its sections. To add an area (Docs, say), add an
 * entry to `areas` with its sections; nothing else needs to change.
 */

/** The documentation site. */
export const DOCS = 'https://docs.romevi.net';

export interface Section {
  to: string;
  label: string;
  /** Only an exact match marks it current (the overview at `/`). */
  end?: boolean;
  /** Other paths that count as this section (everyone's profiles sit with your own). */
  also?: string[];
}

export interface Area {
  label: string;
  sections: Section[];
}

/** `bans`: an anti-cheat service is connected, so staff have bans to decide. */
export function areas(user: User, { bans = false }: { bans?: boolean } = {}): Area[] {
  const list: Area[] = [
    {
      label: 'Play',
      sections: [
        { to: '/browse', label: 'Server list' },
        { to: '/downloads', label: 'Downloads' },
      ],
    },
    {
      label: 'Manage',
      sections: [
        { to: '/', label: 'Overview', end: true },
        { to: '/servers', label: 'Servers' },
        // Hosted assets are for developers, for now.
        ...(usesAssets(user) ? [{ to: '/assets', label: 'Assets' }] : []),
      ],
    },
    {
      label: 'Account',
      sections: [
        { to: '/account', label: 'Account', also: ['/bans'] },
        { to: '/profile', label: 'Profile', also: ['/u/'] },
        { to: '/support', label: 'Support', also: ['/report-mod'] },
      ],
    },
    {
      // The docs are a site of their own: these links leave the portal for it.
      label: 'Docs',
      sections: [
        { to: `${DOCS}/`, label: 'Guides', end: true },
        { to: `${DOCS}/reference`, label: 'Reference' },
        { to: `${DOCS}/natives`, label: 'Natives' },
        { to: `${DOCS}/catalog`, label: 'Game catalog' },
      ],
    },
  ];
  const staff: Section[] = [];
  if (hasRole(user, 'support')) staff.push({ to: '/staff/tickets', label: 'Support queue' }, { to: '/staff/reports', label: 'Reports' }, { to: '/staff/mods', label: 'Server mods' });
  if (hasRole(user, 'admin')) staff.push({ to: '/admin/users', label: 'Users' }, { to: '/admin/anti-cheat', label: 'Anti-cheat' });
  if (reviewsBans(user) && bans) staff.push({ to: '/staff/bans', label: 'Bans' });
  if (staff.length) list.push({ label: 'Staff', sections: staff });
  return list;
}

export function matches(section: Section, pathname: string) {
  if (section.end) return pathname === section.to;
  if (section.also?.some((prefix) => pathname.startsWith(prefix))) return true;
  return pathname === section.to || pathname.startsWith(`${section.to}/`);
}

export function currentArea(list: Area[], pathname: string): Area {
  return list.find((area) => area.sections.some((section) => matches(section, pathname))) ?? list[0]!;
}
