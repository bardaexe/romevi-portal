import { Dialog } from '@base-ui/react/dialog';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LogOut, Menu as MenuIcon, UserRound, X } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { Navigate, NavLink, Outlet, useLocation, useNavigate } from 'react-router';
import { toast } from 'sonner';
import { Wordmark } from '@/components/brand';
import { Menu, MenuItem, MenuLabel, MenuSeparator } from '@/components/ui/menu';
import { Spinner } from '@/components/ui/spinner';
import { api } from '@/lib/api';
import { cn } from '@/lib/cn';
import { PAGE_COLUMN } from '@/lib/layout';
import { hasRole, useMe } from '@/lib/queries';
import { PENDING_LAUNCHER } from '@/lib/launcher';
import type { User } from '@/lib/types';

/*
 * The launcher's layout (vilauncher/docs/DESIGN.md): a black sidebar, the page on `bg-page`, and a
 * tracked uppercase nav at the top right. The nav picks an area; the sidebar lists the area's
 * sections the way the launcher's Settings does, with the accent bar on the current one.
 */

interface Section {
  to: string;
  label: string;
  end?: boolean;
}

interface Area {
  label: string;
  sections: Section[];
}

function areas(user: User): Area[] {
  const list: Area[] = [
    {
      label: 'Manage',
      sections: [
        { to: '/', label: 'Overview', end: true },
        { to: '/servers', label: 'Servers' },
        { to: '/assets', label: 'Assets' },
      ],
    },
    {
      label: 'Play',
      sections: [
        { to: '/browse', label: 'Server list' },
        { to: '/downloads', label: 'Downloads' },
      ],
    },
    {
      label: 'Account',
      sections: [
        { to: '/account', label: 'Account' },
        { to: '/subscription', label: 'Subscription' },
        { to: '/support', label: 'Support' },
      ],
    },
  ];
  const staff: Section[] = [];
  if (hasRole(user, 'support')) staff.push({ to: '/staff/tickets', label: 'Support queue' });
  if (hasRole(user, 'admin')) staff.push({ to: '/admin/users', label: 'Users' });
  if (staff.length) list.push({ label: 'Staff', sections: staff });
  return list;
}

function matches(section: Section, pathname: string) {
  if (section.end) return pathname === section.to;
  return pathname === section.to || pathname.startsWith(`${section.to}/`);
}

function currentArea(list: Area[], pathname: string): Area {
  return list.find((a) => a.sections.some((s) => matches(s, pathname))) ?? list[0]!;
}

/** The group-label style: 11/16, semibold, tracked, uppercase, faint. */
function GroupLabel({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn('text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase', className)}>{children}</div>;
}

/** A section row as in the launcher's Settings sidebar: a tile behind it, a 3 px accent bar on the edge. */
function SectionLink({ section, onNavigate }: { section: Section; onNavigate?: () => void }) {
  return (
    <NavLink
      to={section.to}
      end={section.end}
      onClick={onNavigate}
      className={({ isActive }) =>
        cn(
          'group relative flex h-[40px] items-center pl-4 text-body transition-colors duration-150',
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
            )}
          />
          {isActive && <span aria-hidden className="absolute inset-y-[11px] left-0 w-[3px] rounded-r-full bg-accent" />}
          <span className="relative ml-[6px]">{section.label}</span>
        </>
      )}
    </NavLink>
  );
}

function UserMenu({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const logout = useMutation({
    mutationFn: () => api.post('/auth/logout'),
    onSuccess: () => {
      queryClient.clear();
      navigate('/login');
    },
  });
  return (
    <Menu
      align="start"
      trigger={
        <button className="relative flex h-[52px] w-full cursor-pointer items-center gap-3 pr-[14px] pl-4 text-left">
          <span aria-hidden className="absolute inset-y-[4px] right-[10px] left-[10px] rounded-lg transition-colors duration-150 hover:bg-fill-1" />
          <span className="relative ml-[2px] grid size-8 shrink-0 place-items-center rounded-md bg-fill-3 font-display text-body font-bold text-fg">
            {user.nickname.slice(0, 1).toUpperCase()}
          </span>
          <span className="relative min-w-0">
            <span className="block truncate text-body font-semibold text-fg">{user.nickname}</span>
            <span className="block truncate text-[12px] leading-[16px] text-fg-3">@{user.username}</span>
          </span>
        </button>
      }
    >
      <MenuLabel>Signed in as @{user.username}</MenuLabel>
      <MenuItem onClick={() => navigate('/account')}>
        <UserRound className="size-4 text-fg-3" /> Account
      </MenuItem>
      <MenuSeparator />
      <MenuItem onClick={() => logout.mutate()}>
        <LogOut className="size-4 text-fg-3" /> Sign out
      </MenuItem>
    </Menu>
  );
}

function Sidebar({ user, area }: { user: User; area: Area }) {
  return (
    <aside className="fixed inset-y-0 left-0 hidden w-[clamp(232px,22vw,272px)] flex-col bg-sidebar lg:flex">
      <div className="flex h-[76px] shrink-0 items-end pl-4">
        <Wordmark />
      </div>
      <nav aria-label={area.label} className="min-h-0 flex-1 overflow-y-auto pt-[28px]">
        <GroupLabel className="pb-2 pl-[22px]">{area.label}</GroupLabel>
        {area.sections.map((s) => (
          <SectionLink key={s.to} section={s} />
        ))}
      </nav>
      <div className="pt-[22px] pb-[14px]">
        <UserMenu user={user} />
      </div>
    </aside>
  );
}

/** MANAGE · PLAY · ACCOUNT: told apart by brightness only, no underline, no pill, no accent. */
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

/** Phones and tablets: a bar with the wordmark, and every area in a sheet from the left. */
function MobileBar({ user, list }: { user: User; list: Area[] }) {
  const [open, setOpen] = useState(false);
  return (
    <header className="sticky top-0 z-30 flex h-14 items-center justify-between bg-sidebar px-4 lg:hidden">
      <Wordmark />
      <Dialog.Root open={open} onOpenChange={setOpen}>
        <Dialog.Trigger className="pressable grid size-9 cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg" aria-label="Open menu">
          <MenuIcon className="size-5" strokeWidth={1.75} />
        </Dialog.Trigger>
        <Dialog.Portal>
          <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/45" />
          <Dialog.Popup className="sheet-motion fixed inset-y-0 left-0 z-50 flex w-[272px] flex-col bg-sidebar focus:outline-none">
            <Dialog.Title className="sr-only">Menu</Dialog.Title>
            <div className="flex h-14 shrink-0 items-center justify-between pr-2 pl-4">
              <Wordmark />
              <Dialog.Close className="grid size-9 cursor-pointer place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg" aria-label="Close menu">
                <X className="size-4" />
              </Dialog.Close>
            </div>
            <nav className="min-h-0 flex-1 overflow-y-auto pb-4" aria-label="Portal">
              {list.map((a) => (
                <div key={a.label}>
                  <GroupLabel className="pt-5 pb-2 pl-[22px]">{a.label}</GroupLabel>
                  {a.sections.map((s) => (
                    <SectionLink key={s.to} section={s} onNavigate={() => setOpen(false)} />
                  ))}
                </div>
              ))}
            </nav>
            <div className="border-t border-line py-2">
              <UserMenu user={user} />
            </div>
          </Dialog.Popup>
        </Dialog.Portal>
      </Dialog.Root>
    </header>
  );
}

function VerifyBanner({ user }: { user: User }) {
  const resend = useMutation({
    mutationFn: () => api.post('/auth/email/resend'),
    onSuccess: () => toast.success(`We sent a new link to ${user.email}.`),
  });
  if (user.email_verified_at || user.linked) return null;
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
        <span>Add an email or link a Google, Discord or Steam account to create servers and assets.</span>
      )}
      </div>
    </div>
  );
}

export function AppShell() {
  const { data: user, isPending } = useMe();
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
  // A launcher sign-in started before a provider sign-in, which returns here.
  const pending = sessionStorage.getItem(PENDING_LAUNCHER);
  if (pending) {
    sessionStorage.removeItem(PENDING_LAUNCHER);
    return <Navigate to={`/launcher/authorize?${pending}`} replace />;
  }

  const list = areas(user);
  const area = currentArea(list, location.pathname);

  return (
    <div className="min-h-dvh bg-page lg:pl-[clamp(232px,22vw,272px)]">
      <Sidebar user={user} area={area} />
      <MobileBar user={user} list={list} />
      <header className="hidden h-20 items-center justify-end pt-7 pr-[53px] lg:flex">
        <TopNav list={list} area={area} />
      </header>
      <div className="border-line lg:border-t">
        <VerifyBanner user={user} />
        <main className={cn(PAGE_COLUMN, 'pb-16')}>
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
