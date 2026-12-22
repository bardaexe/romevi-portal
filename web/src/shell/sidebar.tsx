// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { Link, NavLink } from 'react-router';
import { Avatar } from '@/ui/avatar';
import { classNames } from '@/lib/class-names';
import type { User } from '@/features/session';
import type { Area, Section } from './nav';

/** The group-label style: 11/16, semibold, tracked, uppercase, faint. */
export function GroupLabel({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={classNames('text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase', className)}>{children}</div>;
}

/**
 * A section row as in the launcher's Settings sidebar: a tile behind it, a 3 px accent bar on the
 * edge. In the phone menu (`tall`) rows are 44 px, a comfortable touch target.
 */
export function SectionLink({ section, onNavigate, tall }: { section: Section; onNavigate?: () => void; tall?: boolean }) {
  return (
    <NavLink
      to={section.to}
      end={section.end}
      onClick={onNavigate}
      className={({ isActive }) =>
        classNames(
          'group relative flex items-center pl-4 text-body transition-colors duration-150',
          tall ? 'h-[44px] focus-visible:outline-none' : 'h-[40px]',
          isActive ? 'font-semibold text-fg' : 'text-fg/70 hover:text-fg',
        )
      }
    >
      {({ isActive }) => (
        <>
          <span
            aria-hidden
            className={classNames(
              'absolute inset-y-[2px] right-[10px] left-[10px] -z-0 rounded-lg transition-colors duration-150',
              isActive ? 'bg-fill-2' : 'group-hover:bg-fill-1',
              // The phone menu draws keyboard focus on the tile, inside the sheet's edges.
              tall && 'group-focus-visible:outline-2 group-focus-visible:outline-offset-0 group-focus-visible:outline-focus',
            )}
          />
          {isActive && <span aria-hidden className={classNames('absolute left-0 w-[3px] rounded-r-full bg-accent', tall ? 'inset-y-[13px]' : 'inset-y-[11px]')} />}
          <span className="relative ml-[6px]">{section.label}</span>
        </>
      )}
    </NavLink>
  );
}

/** The signed-in person at the foot of the sidebar: a link to their account. */
export function UserLink({ user, onNavigate }: { user: User; onNavigate?: () => void }) {
  return (
    <NavLink to="/account" onClick={onNavigate} className="group relative flex h-[52px] w-full items-center gap-3 pr-[14px] pl-4 text-left">
      {({ isActive }) => (
        <>
          <span
            aria-hidden
            className={classNames(
              'absolute inset-y-[4px] right-[10px] left-[10px] rounded-lg transition-colors duration-150',
              isActive ? 'bg-fill-2' : 'group-hover:bg-fill-1',
            )}
          />
          <Avatar name={user.nickname} url={user.avatar_url} className="relative ml-[2px]" />
          <span className="relative min-w-0">
            <span className="block truncate text-body font-semibold text-fg">{user.nickname}</span>
            <span className="block truncate text-[12px] leading-[16px] text-fg-3">@{user.username}</span>
          </span>
        </>
      )}
    </NavLink>
  );
}

/** Wide screens: the current area's sections down the left, the signed-in person at its foot. */
export function Sidebar({ user, area }: { user: User; area: Area }) {
  return (
    <aside className="fixed top-16 bottom-0 left-0 hidden w-[clamp(232px,22vw,272px)] flex-col border-r border-line lg:flex">
      <nav aria-label={area.label} className="min-h-0 flex-1 overflow-y-auto pt-6">
        <GroupLabel className="pb-2 pl-[22px]">{area.label}</GroupLabel>
        {area.sections.map((section) => (
          <SectionLink key={section.to} section={section} />
        ))}
      </nav>
      <div className="pt-[22px] pb-[14px]">
        <UserLink user={user} />
        <Link to="/terms" className="mt-1 block pl-[22px] text-caption text-fg-4 hover:text-fg-3">
          Terms
        </Link>
        <Link to="/privacy" className="mt-1 block pl-[22px] text-caption text-fg-4 hover:text-fg-3">
          Privacy
        </Link>
        <Link to="/licenses" className="mt-1 block pl-[22px] text-caption text-fg-4 hover:text-fg-3">
          Licenses
        </Link>
      </div>
    </aside>
  );
}
