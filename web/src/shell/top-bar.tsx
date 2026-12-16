// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { NavLink } from 'react-router';
import { Wordmark } from '@/ui/brand';
import { classNames } from '@/lib/class-names';
import { FriendsButton } from './friends';
import type { Area } from './nav';

/** PLAY · MANAGE · ACCOUNT: told apart by brightness only, no underline, no pill, no accent. */
function TopNav({ list, area }: { list: Area[]; area: Area }) {
  return (
    <nav aria-label="Areas" className="flex items-center gap-[42px]">
      {list.map((navigationArea) => {
        const current = navigationArea === area;
        return (
          <NavLink
            key={navigationArea.label}
            to={navigationArea.sections[0]!.to}
            aria-current={current ? 'page' : undefined}
            className={classNames(
              '-me-[0.1em] rounded-[2px] font-display text-[16px] leading-[28px] font-bold tracking-[0.1em] uppercase transition-colors duration-150',
              current ? 'text-fg' : 'text-fg-3 hover:text-fg-2',
            )}
          >
            {navigationArea.label}
          </NavLink>
        );
      })}
    </nav>
  );
}

/** Wide screens: the navbar over everything, the wordmark on its left and the areas on its right. */
export function TopBar({ list, area }: { list: Area[]; area: Area }) {
  return (
    <header className="fixed inset-x-0 top-0 z-30 hidden h-16 items-center justify-between border-b border-line bg-page/85 pr-[53px] pl-4 backdrop-blur-md lg:flex">
      <NavLink to="/browse" aria-label="ROME VI Portal" className="rounded-md">
        <Wordmark />
      </NavLink>
      <div className="flex items-center gap-6">
        <TopNav list={list} area={area} />
        <FriendsButton className="-my-1 xl:hidden" />
      </div>
    </header>
  );
}
