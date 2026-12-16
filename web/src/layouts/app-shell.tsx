// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Avatar } from '@/components/ui/avatar';
import { Dialog } from '@base-ui/react/dialog';
import { useMutation } from '@tanstack/react-query';
import { Menu as MenuIcon, Users, X } from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Link, Navigate, NavLink, Outlet, useLocation } from 'react-router';
import { toast } from 'sonner';
import { Wordmark } from '@/components/brand';
import { FriendsPanel, useIncomingCount } from '@/components/friends/friends-panel';
import { Spinner } from '@/components/ui/spinner';
import { api } from '@/lib/api';
import { cn } from '@/lib/cn';
import { PAGE_COLUMN } from '@/lib/layout';
import { useMe } from '@/lib/queries';
import { areas, currentArea, type Area, type Section } from './nav';
import { PENDING_AUTHORIZE } from '@/lib/oauth';
import type { User } from '@/lib/types';
import { ChatProvider, useChat, useUnreadMessages } from '@/lib/chat';

/*
 * One navbar across the top: the wordmark on the left, a tracked uppercase nav of areas on the
 * right. Below it, the sidebar lists the current area's sections the way the launcher's Settings
 * does (the accent bar on the current one), and the friends list mirrors it on the right. Both
 * sit on the page colour, set off by a hairline only, so the page stays the focus.
 */

/** The group-label style: 11/16, semibold, tracked, uppercase, faint. */
function GroupLabel({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn('text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase', className)}>{children}</div>;
}

/**
 * A section row as in the launcher's Settings sidebar: a tile behind it, a 3 px accent bar on the
 * edge. In the phone menu (`tall`) rows are 44 px, a comfortable touch target.
 */
function SectionLink({ section, onNavigate, tall }: { section: Section; onNavigate?: () => void; tall?: boolean }) {
  return (
    <NavLink
      to={section.to}
      end={section.end}
      onClick={onNavigate}
      className={({ isActive }) =>
        cn(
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
            className={cn(
              'absolute inset-y-[2px] right-[10px] left-[10px] -z-0 rounded-lg transition-colors duration-150',
              isActive ? 'bg-fill-2' : 'group-hover:bg-fill-1',
              // The phone menu draws keyboard focus on the tile, inside the sheet's edges.
              tall && 'group-focus-visible:outline-2 group-focus-visible:outline-offset-0 group-focus-visible:outline-focus',
            )}
          />
          {isActive && <span aria-hidden className={cn('absolute left-0 w-[3px] rounded-r-full bg-accent', tall ? 'inset-y-[13px]' : 'inset-y-[11px]')} />}
          <span className="relative ml-[6px]">{section.label}</span>
        </>
      )}
    </NavLink>
  );
}

/** The signed-in person at the foot of the sidebar: a link to their account. */
function UserLink({ user, onNavigate }: { user: User; onNavigate?: () => void }) {
  return (
    <NavLink to="/account" onClick={onNavigate} className="group relative flex h-[52px] w-full items-center gap-3 pr-[14px] pl-4 text-left">
      {({ isActive }) => (
        <>
          <span
            aria-hidden
            className={cn(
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

function Sidebar({ user, area }: { user: User; area: Area }) {
  return (
    <aside className="fixed top-16 bottom-0 left-0 hidden w-[clamp(232px,22vw,272px)] flex-col border-r border-line lg:flex">
      <nav aria-label={area.label} className="min-h-0 flex-1 overflow-y-auto pt-6">
        <GroupLabel className="pb-2 pl-[22px]">{area.label}</GroupLabel>
        {area.sections.map((s) => (
          <SectionLink key={s.to} section={s} />
        ))}
      </nav>
      <div className="pt-[22px] pb-[14px]">
        <UserLink user={user} />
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

/** PLAY · MANAGE · ACCOUNT: told apart by brightness only, no underline, no pill, no accent. */
function TopNav({ list, area }: { list: Area[]; area: Area }) {
  return (
    <nav aria-label="Areas" className="flex items-center gap-[42px]">
      {list.map((a) => {
        const current = a === area;
        return (
          <NavLink
            key={a.label}
            to={a.sections[0]!.to}
            aria-current={current ? 'page' : undefined}
            className={cn(
              '-me-[0.1em] rounded-[2px] font-display text-[16px] leading-[28px] font-bold tracking-[0.1em] uppercase transition-colors duration-150',
              current ? 'text-fg' : 'text-fg-3 hover:text-fg-2',
            )}
          >
            {a.label}
          </NavLink>
        );
      })}
    </nav>
  );
}

/** Wide screens: the friends list down the right edge, the sidebar's mirror. */
function FriendsRail() {
  return (
    <aside aria-label="Friends" className="fixed top-16 right-0 bottom-0 hidden w-[clamp(248px,20vw,288px)] flex-col border-l border-line xl:flex">
      <FriendsPanel className="h-full" />
    </aside>
  );
}

/** Narrower screens: a button that opens the friends list from the right, with a dot for requests. */
function FriendsButton({ className, touch }: { className?: string; touch?: boolean }) {
  const [open, setOpen] = useState(false);
  const incoming = useIncomingCount();
  const unread = useUnreadMessages();
  const { shown } = useChat();
  const location = useLocation();
  useEffect(() => setOpen(false), [location.pathname]);
  // A conversation opened from elsewhere (a profile's Message button) shows here when there is no rail.
  useEffect(() => {
    if (shown && !window.matchMedia('(min-width: 1280px)').matches) setOpen(true);
  }, [shown]);
  return (
    <Dialog.Root open={open} onOpenChange={setOpen}>
      <Dialog.Trigger
        className={cn('pressable relative grid cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg', touch ? 'size-11' : 'size-9', className)}
        aria-label={incoming ? `Friends, ${incoming} ${incoming === 1 ? 'request' : 'requests'}` : unread ? `Friends, ${unread} unread ${unread === 1 ? 'message' : 'messages'}` : 'Friends'}
      >
        <Users className="size-5" strokeWidth={1.75} />
        {incoming + unread > 0 && <span aria-hidden className={cn('absolute size-2 rounded-full bg-accent ring-2 ring-page', touch ? 'top-2.5 right-2.5' : 'top-1.5 right-1.5')} />}
      </Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/45" />
        <Dialog.Popup className="sheet-motion-right fixed inset-y-0 right-0 z-50 flex w-[min(300px,88vw)] flex-col border-l border-line bg-ground pt-[env(safe-area-inset-top)] pr-[env(safe-area-inset-right)] pb-[env(safe-area-inset-bottom)] focus:outline-none">
          <Dialog.Title className="sr-only">Friends</Dialog.Title>
          <FriendsPanel className="h-full" onClose={() => setOpen(false)} />
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

/** Wide screens: the navbar over everything, the wordmark on its left and the areas on its right. */
function TopBar({ list, area }: { list: Area[]; area: Area }) {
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

/** The width at which the top bar and sidebar take over from the phone and tablet bar (Tailwind `lg`). */
const WIDE = '(min-width: 1024px)';

/**
 * Phones and tablets: a bar with the wordmark, the friends button and a menu button. The menu is a
 * sheet from the left, where the sidebar lives on wide screens, listing every area and its
 * sections. It is a modal dialog: focus moves into it (to the current page), stays inside while
 * it is open, Escape or the backdrop closes it, and focus goes back to the menu button. It closes
 * itself after a navigation and when the window grows wide enough for the sidebar.
 */
function MobileBar({ user, list, area }: { user: User; list: Area[]; area: Area }) {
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
                  {list.map((a) => (
                    <section key={a.label} aria-labelledby={`menu-${a.label}`}>
                      <GroupLabel className={cn('pt-5 pb-2 pl-[22px]', a === area && 'text-fg-3')}>
                        <h2 id={`menu-${a.label}`}>{a.label}</h2>
                      </GroupLabel>
                      {a.sections.map((s) => (
                        <SectionLink key={s.to} section={s} tall />
                      ))}
                    </section>
                  ))}
                </nav>
                <div className="shrink-0 border-t border-line pt-2 pb-2">
                  <UserLink user={user} />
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

function VerifyBanner({ user }: { user: User }) {
  const resend = useMutation({
    mutationFn: () => api.post('/auth/email/resend'),
    onSuccess: () => toast.success(`We sent a new link to ${user.email}.`),
  });
  if (user.email_verified_at) return null;
  return (
    <div className="border-b border-line">
      <div className={cn(PAGE_COLUMN, 'flex items-center gap-2.5 py-3 text-secondary text-fg-2')}>
      <span aria-hidden className="size-2 shrink-0 rounded-full bg-warn" />
      {user.email ? (
        <span>
          Confirm your email ({user.email}) to create servers and assets.{' '}
          <button className="cursor-pointer font-medium text-accent-fg hover:underline" onClick={() => resend.mutate()} disabled={resend.isPending}>
            Send the link again
          </button>
        </span>
      ) : (
        <span>Add an email on your account page and confirm it to create servers and assets.</span>
      )}
      </div>
    </div>
  );
}

export function AppShell() {
  const { data: user, isPending } = useMe();
  if (user) {
    return (
      <ChatProvider userId={user.id}>
        <Shell user={user} />
      </ChatProvider>
    );
  }
  return <Shell user={user ?? null} pending={isPending} />;
}

function Shell({ user, pending: isPending = false }: { user: User | null; pending?: boolean }) {
  const location = useLocation();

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
    const next = location.pathname === '/' ? '' : `?next=${encodeURIComponent(location.pathname + location.search)}`;
    return <Navigate to={`/login${next}`} replace />;
  }
  // A program's sign-in request that was waiting while this account was made.
  const pending = sessionStorage.getItem(PENDING_AUTHORIZE);
  if (pending) {
    sessionStorage.removeItem(PENDING_AUTHORIZE);
    return <Navigate to={`/oauth/authorize?${pending}`} replace />;
  }

  const list = areas(user);
  const area = currentArea(list, location.pathname);

  return (
    <div className="min-h-dvh bg-page lg:pt-16 lg:pl-[clamp(232px,22vw,272px)] xl:pr-[clamp(248px,20vw,288px)]">
      <TopBar list={list} area={area} />
      <Sidebar user={user} area={area} />
      <FriendsRail />
      <MobileBar user={user} list={list} area={area} />
      <div>
        <VerifyBanner user={user} />
        <main className={cn(PAGE_COLUMN, 'pb-[calc(4rem+env(safe-area-inset-bottom))]')}>
          <div key={location.pathname} className="page-enter">
            <Outlet />
          </div>
        </main>
      </div>
    </div>
  );
}

/** A page's header: Schibsted Grotesk 20/28, a quiet line under it, an action on the right. */
export function PageHeader({ title, description, action }: { title: string; description?: ReactNode; action?: ReactNode }) {
  return (
    <div className="mb-8 flex flex-col gap-4 pt-10 sm:flex-row sm:items-end sm:justify-between">
      <div className="min-w-0">
        <h1 className="font-display text-section font-semibold text-fg">{title}</h1>
        {description && <p className="mt-1 max-w-[680px] text-secondary text-fg-3">{description}</p>}
      </div>
      {action && <div className="flex shrink-0 gap-2">{action}</div>}
    </div>
  );
}
