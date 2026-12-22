// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Dialog } from '@base-ui/react/dialog';
import { Menu as MenuIcon, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Link, NavLink, useLocation } from 'react-router';
import { Wordmark } from '@/ui/brand';
import { classNames } from '@/lib/class-names';
import type { User } from '@/features/session';
import { FriendsButton } from './friends';
import type { Area } from './nav';
import { GroupLabel, SectionLink, UserLink } from './sidebar';

/** The width at which the top bar and sidebar take over from the phone and tablet bar (Tailwind `lg`). */
const WIDE = '(min-width: 1024px)';

/**
 * Phones and tablets: a bar with the wordmark, the friends button and a menu button. The menu is a
 * sheet from the left, where the sidebar lives on wide screens, listing every area and its
 * sections. It is a modal dialog: focus moves into it (to the current page), stays inside while
 * it is open, Escape or the backdrop closes it, and focus goes back to the menu button. It closes
 * itself after a navigation and when the window grows wide enough for the sidebar.
 */
export function MobileBar({ user, list, area }: { user: User; list: Area[]; area: Area }) {
  const [open, setOpen] = useState(false);
  const location = useLocation();
  const popup = useRef<HTMLDivElement>(null);
  useEffect(() => setOpen(false), [location.pathname]);
  useEffect(() => {
    const wide = window.matchMedia(WIDE);
    const close = () => wide.matches && setOpen(false);
    wide.addEventListener('change', close);
    return () => wide.removeEventListener('change', close);
  }, []);
  return (
    <header className="sticky top-0 z-30 border-b border-line bg-page/85 pt-[env(safe-area-inset-top)] backdrop-blur-md lg:hidden">
      <div className="flex h-14 items-center justify-between gap-2 pr-[max(8px,env(safe-area-inset-right))] pl-[max(16px,env(safe-area-inset-left))]">
        <NavLink to="/browse" aria-label="ROME VI Portal, server list" className="-mx-1 rounded-md px-1 py-1">
          <Wordmark />
        </NavLink>
        <div className="flex items-center">
          <FriendsButton touch />
          <Dialog.Root open={open} onOpenChange={setOpen}>
            <Dialog.Trigger
              className="pressable grid size-11 cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg"
              aria-label="Menu"
            >
              <MenuIcon className="size-5" strokeWidth={1.75} />
            </Dialog.Trigger>
            <Dialog.Portal>
              <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/45" />
              <Dialog.Popup
                ref={popup}
                initialFocus={() => popup.current?.querySelector<HTMLElement>('nav [aria-current="page"]') ?? true}
                className="sheet-motion fixed inset-y-0 left-0 z-50 flex w-[min(300px,86vw)] flex-col border-r border-line bg-ground pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] focus:outline-none"
              >
                <Dialog.Title className="sr-only">Menu</Dialog.Title>
                <div className="flex h-14 shrink-0 items-center justify-between pr-1.5 pl-4">
                  <Wordmark />
                  <Dialog.Close
                    className="pressable grid size-11 cursor-pointer place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg"
                    aria-label="Close menu"
                  >
                    <X className="size-5" strokeWidth={1.75} />
                  </Dialog.Close>
                </div>
                <nav className="min-h-0 flex-1 overflow-y-auto overscroll-contain pb-4" aria-label="Portal">
                  {list.map((navigationArea) => (
                    <section key={navigationArea.label} aria-labelledby={`menu-${navigationArea.label}`}>
                      <GroupLabel className={classNames('pt-5 pb-2 pl-[22px]', navigationArea === area && 'text-fg-3')}>
                        <h2 id={`menu-${navigationArea.label}`}>{navigationArea.label}</h2>
                      </GroupLabel>
                      {navigationArea.sections.map((section) => (
                        <SectionLink key={section.to} section={section} tall />
                      ))}
                    </section>
                  ))}
                </nav>
                <div className="shrink-0 border-t border-line pt-2 pb-2">
                  <UserLink user={user} />
                  <Link to="/terms" className="flex h-11 items-center pl-[22px] text-secondary text-fg-4 hover:text-fg-3">
                    Terms
                  </Link>
                  <Link to="/privacy" className="flex h-11 items-center pl-[22px] text-secondary text-fg-4 hover:text-fg-3">
                    Privacy
                  </Link>
                  <Link to="/licenses" className="flex h-11 items-center pl-[22px] text-secondary text-fg-4 hover:text-fg-3">
                    Licenses
                  </Link>
                </div>
              </Dialog.Popup>
            </Dialog.Portal>
          </Dialog.Root>
        </div>
      </div>
    </header>
  );
}
