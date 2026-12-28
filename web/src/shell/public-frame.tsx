// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link, NavLink, Outlet, useLocation } from 'react-router';
import { NOT_AFFILIATED, SITE_LINKS } from '../../shared/public-pages';
import { Wordmark } from '@/ui/brand';
import { buttonClass } from '@/ui/button';
import { classNames } from '@/lib/class-names';
import { PAGE_COLUMN } from '@/lib/layout';
import { DOCS } from './nav';

/*
 * The frame of the pages everyone can open, for visitors without an account: one bar with the
 * wordmark, the pages and Sign in, the page itself, and a footer that leads on. Someone signed
 * in gets the same pages in the portal's own frame (app-shell.tsx).
 */

const LINK = 'inline-flex min-h-11 items-center rounded-[2px] text-body transition-colors duration-150 hover:text-fg';

function PublicBar() {
  const { pathname, search } = useLocation();
  const link = ({ isActive }: { isActive: boolean }) => classNames(LINK, isActive ? 'font-semibold text-fg' : 'text-fg-3');
  return (
    <header className="sticky top-0 z-30 border-b border-line bg-page/85 pt-[env(safe-area-inset-top)] backdrop-blur-md">
      {/* Phones: the pages get a line of their own under the wordmark. */}
      <div className={classNames(PAGE_COLUMN, 'mx-auto flex max-w-[1240px] flex-wrap items-center justify-between gap-x-8 py-1.5 sm:min-h-16')}>
        <Link to="/browse" aria-label="ROME VI Portal, server list" className="rounded-md">
          <Wordmark />
        </Link>
        <nav aria-label="Portal" className="order-last flex gap-6 max-sm:basis-full sm:order-none sm:mr-auto">
          <NavLink to="/browse" className={link}>
            Server list
          </NavLink>
          <NavLink to="/downloads" className={link}>
            Downloads
          </NavLink>
          <a href={`${DOCS}/`} className={classNames(LINK, 'text-fg-3')}>
            Docs
          </a>
        </nav>
        <Link to={`/login?next=${encodeURIComponent(pathname + search)}`} className={buttonClass({ variant: 'primary', className: 'my-1.5' })}>
          Sign in
        </Link>
      </div>
    </header>
  );
}

function PublicFooter() {
  return (
    <footer className="mt-auto border-t border-line">
      <div className={classNames(PAGE_COLUMN, 'mx-auto max-w-[1240px] pt-4 pb-[calc(2rem+env(safe-area-inset-bottom))]')}>
        <nav aria-label="ROME VI" className="flex flex-wrap gap-x-6">
          {SITE_LINKS.map((site) => (
            <a key={site.href} href={site.href} className={classNames(LINK, 'text-fg-3')}>
              {site.label}
            </a>
          ))}
          <Link to="/privacy" className={classNames(LINK, 'text-fg-3')}>
            Privacy
          </Link>
          <Link to="/licenses" className={classNames(LINK, 'text-fg-3')}>
            Licenses
          </Link>
        </nav>
        <p className="mt-2 text-caption text-fg-4">{NOT_AFFILIATED}</p>
      </div>
    </footer>
  );
}

export function PublicFrame() {
  const { pathname } = useLocation();
  return (
    <div className="flex min-h-dvh flex-col bg-page">
      <PublicBar />
      <main className={classNames(PAGE_COLUMN, 'mx-auto max-w-[1240px] pb-16')}>
        <div key={pathname} className="page-enter">
          <Outlet />
        </div>
      </main>
      <PublicFooter />
    </div>
  );
}
