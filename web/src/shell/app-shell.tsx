// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect } from 'react';
import { Navigate, Outlet, useLocation, useMatches } from 'react-router';
import { Spinner } from '@/ui/spinner';
import { classNames } from '@/lib/class-names';
import { PAGE_COLUMN } from '@/lib/layout';
import { useGuardStatus } from '@/features/bans';
import { PENDING_AUTHORIZE, reviewsBans, useMe, type User } from '@/features/session';
import { PortalSocial } from '@/features/social';
import { FriendsRail } from './friends';
import { MobileBar } from './mobile-bar';
import { areas, currentArea } from './nav';
import { PublicFrame } from './public-frame';
import { Sidebar } from './sidebar';
import { TopBar } from './top-bar';
import { VerifyBanner } from './verify-banner';

/*
 * One navbar across the top: the wordmark on the left, a tracked uppercase nav of areas on the
 * right. Below it, the sidebar lists the current area's sections the way the launcher's Settings
 * does (the accent bar on the current one), and the friends list mirrors it on the right. Both
 * sit on the page colour, set off by a hairline only, so the page stays the focus.
 */

/** A route's `handle` when everyone can open it: without an account it gets the public frame. */
export const OPEN = { open: true } as const;

export function AppShell() {
  const { data: user, isPending } = useMe();
  return (
    <PortalSocial user={user ?? null}>
      <Shell user={user ?? null} pending={!user && isPending} />
    </PortalSocial>
  );
}

function Shell({ user, pending: isPending = false }: { user: User | null; pending?: boolean }) {
  const location = useLocation();
  const isOpen = useMatches().some((match) => match.handle === OPEN);
  const guard = useGuardStatus(reviewsBans(user));

  useEffect(() => {
    window.scrollTo(0, 0);
  }, [location.pathname]);

  if (isPending) {
    return (
      <div className="grid min-h-dvh place-items-center text-accent">
        <Spinner className="size-5" />
      </div>
    );
  }
  if (!user) {
    if (isOpen) return <PublicFrame />;
    const next = location.pathname === '/' ? '' : `?next=${encodeURIComponent(location.pathname + location.search)}`;
    return <Navigate to={`/login${next}`} replace />;
  }
  // A program's sign-in request that was waiting while this account was made.
  const pending = sessionStorage.getItem(PENDING_AUTHORIZE);
  if (pending) {
    sessionStorage.removeItem(PENDING_AUTHORIZE);
    return <Navigate to={`/oauth/authorize?${pending}`} replace />;
  }

  const list = areas(user, { bans: guard.data?.connected });
  const area = currentArea(list, location.pathname);

  return (
    <div className="min-h-dvh bg-page lg:pt-16 lg:pl-[clamp(232px,22vw,272px)] xl:pr-[clamp(248px,20vw,288px)]">
      <TopBar list={list} area={area} />
      <Sidebar user={user} area={area} />
      <FriendsRail />
      <MobileBar user={user} list={list} area={area} />
      <div>
        <VerifyBanner user={user} />
        <main className={classNames(PAGE_COLUMN, 'pb-[calc(4rem+env(safe-area-inset-bottom))]')}>
          <div key={location.pathname} className="page-enter">
            <Outlet />
          </div>
        </main>
      </div>
    </div>
  );
}
