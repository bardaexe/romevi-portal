import { Dialog } from '@base-ui/react/dialog';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
  CreditCard,
  Download,
  Globe,
  Inbox,
  LayoutDashboard,
  LifeBuoy,
  LogOut,
  Menu as MenuIcon,
  Package,
  Server,
  UserRound,
  Users,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { Navigate, NavLink, Outlet, useLocation, useNavigate } from 'react-router';
import { toast } from 'sonner';
import { Wordmark } from '@/components/brand';
import { Menu, MenuItem, MenuLabel, MenuSeparator } from '@/components/ui/menu';
import { Spinner } from '@/components/ui/spinner';
import { api } from '@/lib/api';
import { cn } from '@/lib/cn';
import { hasRole, useMe } from '@/lib/queries';
import type { User } from '@/lib/types';

interface Item {
  to: string;
  label: string;
  icon: LucideIcon;
  end?: boolean;
}

const main: Item[] = [
  { to: '/', label: 'Overview', icon: LayoutDashboard, end: true },
  { to: '/servers', label: 'Servers', icon: Server },
  { to: '/assets', label: 'Assets', icon: Package },
  { to: '/browse', label: 'Server list', icon: Globe },
  { to: '/downloads', label: 'Downloads', icon: Download },
];

const more: Item[] = [
  { to: '/subscription', label: 'Subscription', icon: CreditCard },
  { to: '/support', label: 'Support', icon: LifeBuoy },
  { to: '/account', label: 'Account', icon: UserRound },
];

function staff(user: User): Item[] {
  const items: Item[] = [];
  if (hasRole(user, 'support')) items.push({ to: '/staff/tickets', label: 'Support queue', icon: Inbox });
  if (hasRole(user, 'admin')) items.push({ to: '/admin/users', label: 'Users', icon: Users });
  return items;
}

function NavItem({ item, onNavigate }: { item: Item; onNavigate?: () => void }) {
  const Icon = item.icon;
  return (
    <NavLink
      to={item.to}
      end={item.end}
      onClick={onNavigate}
      className={({ isActive }) =>
        cn(
          // Used many times a day: colour only, no movement.
          'flex h-9 items-center gap-3 rounded-lg px-3 text-sm transition-colors duration-150',
          isActive ? 'bg-white/7 text-fg' : 'text-muted hover:bg-white/4 hover:text-fg',
        )
      }
    >
      <Icon className="size-4 shrink-0" strokeWidth={1.75} />
      {item.label}
    </NavLink>
  );
}

function Nav({ user, onNavigate }: { user: User; onNavigate?: () => void }) {
  const staffItems = staff(user);
  return (
    <nav className="flex flex-1 flex-col gap-6 overflow-y-auto px-3" aria-label="Portal">
      <div className="flex flex-col gap-0.5">
        {main.map((i) => (
          <NavItem key={i.to} item={i} onNavigate={onNavigate} />
        ))}
      </div>
      <div className="flex flex-col gap-0.5">
        {more.map((i) => (
          <NavItem key={i.to} item={i} onNavigate={onNavigate} />
        ))}
      </div>
      {staffItems.length > 0 && (
        <div className="flex flex-col gap-0.5">
          <div className="px-3 pb-1 text-[11px] font-medium tracking-wider text-faint uppercase">Staff</div>
          {staffItems.map((i) => (
            <NavItem key={i.to} item={i} onNavigate={onNavigate} />
          ))}
        </div>
      )}
    </nav>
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
        <button className="pressable flex w-full items-center gap-3 rounded-lg p-2 text-left hover:bg-white/4">
          <span className="grid size-8 shrink-0 place-items-center rounded-full bg-accent-soft text-sm font-semibold text-accent">
            {user.nickname.slice(0, 1).toUpperCase()}
          </span>
          <span className="min-w-0">
            <span className="block truncate text-sm font-medium">{user.nickname}</span>
            <span className="block truncate text-xs text-muted">@{user.username}</span>
          </span>
        </button>
      }
    >
      <MenuLabel>Signed in as @{user.username}</MenuLabel>
      <MenuItem onClick={() => navigate('/account')}>
        <UserRound className="size-4 text-muted" /> Account
      </MenuItem>
      <MenuSeparator />
      <MenuItem onClick={() => logout.mutate()}>
        <LogOut className="size-4 text-muted" /> Sign out
      </MenuItem>
    </Menu>
  );
}

function VerifyBanner({ user }: { user: User }) {
  const resend = useMutation({
    mutationFn: () => api.post('/auth/email/resend'),
    onSuccess: () => toast.success(`We sent a new link to ${user.email}.`),
  });
  if (user.email_verified_at || user.linked) return null;
  return (
    <div className="border-b border-warn/15 bg-warn/8 px-4 py-2.5 text-center text-[13px] text-warn sm:px-8">
      {user.email ? (
        <>
          Confirm your email ({user.email}) to create servers and assets.{' '}
          <button className="font-medium underline underline-offset-2 hover:text-fg" onClick={() => resend.mutate()} disabled={resend.isPending}>
            Send the link again
          </button>
        </>
      ) : (
        <>Add an email or link a Google, Discord or Steam account to create servers and assets.</>
      )}
    </div>
  );
}

export function AppShell() {
  const { data: user, isPending } = useMe();
  const location = useLocation();
  const [open, setOpen] = useState(false);

  useEffect(() => {
    window.scrollTo(0, 0);
  }, [location.pathname]);

  if (isPending) {
    return (
      <div className="grid min-h-dvh place-items-center text-muted">
        <Spinner className="size-5" />
      </div>
    );
  }
  if (!user) {
    const next = location.pathname === '/' ? '' : `?next=${encodeURIComponent(location.pathname + location.search)}`;
    return <Navigate to={`/login${next}`} replace />;
  }

  return (
    <div className="min-h-dvh lg:pl-64">
      <aside className="fixed inset-y-0 left-0 hidden w-64 flex-col border-r border-line bg-surface/60 lg:flex">
        <div className="px-5 pt-5 pb-6">
          <Wordmark />
        </div>
        <Nav user={user} />
        <div className="border-t border-line p-3">
          <UserMenu user={user} />
        </div>
      </aside>

      {/* Phones and tablets: a top bar and a sheet. */}
      <header className="sticky top-0 z-30 flex h-14 items-center justify-between border-b border-line bg-bg/80 px-4 backdrop-blur lg:hidden">
        <Wordmark />
        <Dialog.Root open={open} onOpenChange={setOpen}>
          <Dialog.Trigger className="pressable grid size-9 place-items-center rounded-lg text-muted hover:bg-white/6 hover:text-fg" aria-label="Open menu">
            <MenuIcon className="size-5" />
          </Dialog.Trigger>
          <Dialog.Portal>
            <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/60" />
            <Dialog.Popup className="sheet-motion fixed inset-y-0 left-0 z-50 flex w-72 flex-col border-r border-line bg-surface pt-5 focus:outline-none">
              <Dialog.Title className="sr-only">Menu</Dialog.Title>
              <div className="px-5 pb-6">
                <Wordmark />
              </div>
              <Nav user={user} onNavigate={() => setOpen(false)} />
              <div className="border-t border-line p-3">
                <UserMenu user={user} />
              </div>
            </Dialog.Popup>
          </Dialog.Portal>
        </Dialog.Root>
      </header>

      <VerifyBanner user={user} />
      <main className="mx-auto w-full max-w-6xl px-4 py-8 sm:px-8 sm:py-10">
        <div key={location.pathname} className="page-enter">
          <Outlet />
        </div>
      </main>
    </div>
  );
}

export function PageHeader({ title, description, action }: { title: string; description?: React.ReactNode; action?: React.ReactNode }) {
  return (
    <div className="mb-8 flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">{title}</h1>
        {description && <p className="mt-1.5 max-w-2xl text-sm text-muted">{description}</p>}
      </div>
      {action}
    </div>
  );
}

