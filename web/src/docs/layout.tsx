import { Dialog } from '@base-ui/react/dialog';
import { BookOpen, Boxes, ChevronRight, Cpu, Menu as MenuIcon, Search, Sparkles, X } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { Link, NavLink, Outlet, useLocation } from 'react-router';
import { Logo } from '@/components/brand';
import { cn } from '@/lib/cn';
import { guideByPath, manifest } from './data';
import { clearDocMeta } from './meta';
import { SearchDialog } from './search-dialog';
import type { NavAudience } from './types';

/*
 * The docs' frame, for everyone, signed in or not: a top bar with the mark and the search, the
 * sidebar on the left (an audience's guides, then the reference, the natives and the catalog),
 * the page in the middle. On phones the sidebar is a sheet from the left, as in the portal.
 */

const SIDEBAR = 'w-[clamp(240px,22vw,280px)]';
const SIDEBAR_PAD = 'lg:pl-[clamp(240px,22vw,280px)]';

/** "ROME VI" then "Docs" in pink script, as the portal sets "Portal". */
export function DocsMark() {
  return (
    <span className="flex items-center gap-2.5">
      <Logo className="h-8 w-auto" />
      <span className="flex items-baseline leading-none">
        <span className="font-display text-[19px] font-extrabold tracking-[-0.02em] text-fg">ROME VI</span>
        <span className="ml-1 font-script text-[22px] text-accent-fg">Docs</span>
      </span>
    </span>
  );
}

function GroupLabel({ children, className }: { children: ReactNode; className?: string }) {
  return <div className={cn('text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase', className)}>{children}</div>;
}

/** A sidebar row, as the portal's: a tile behind it, the accent bar on the current one. */
function NavRow({ to, children, end, onNavigate, icon: Icon }: { to: string; children: ReactNode; end?: boolean; onNavigate?: () => void; icon?: typeof BookOpen }) {
  return (
    <NavLink
      to={to}
      end={end}
      onClick={onNavigate}
      className={({ isActive }) =>
        cn('group relative flex min-h-[34px] items-center pointer-coarse:min-h-11 py-1.5 pr-3 pl-4 text-[14px] leading-[20px] transition-colors duration-150', isActive ? 'font-semibold text-fg' : 'text-fg/70 hover:text-fg')
      }
    >
      {({ isActive }) => (
        <>
          <span aria-hidden className={cn('absolute inset-y-[1px] right-[10px] left-[10px] rounded-lg transition-colors duration-150', isActive ? 'bg-fill-2' : 'group-hover:bg-fill-1')} />
          {isActive && <span aria-hidden className="absolute inset-y-[9px] left-0 w-[3px] rounded-r-full bg-accent" />}
          <span className="relative ml-[6px] flex min-w-0 items-center gap-2">
            {Icon && <Icon className="size-4 shrink-0 text-fg-3" strokeWidth={1.75} />}
            <span className="min-w-0">{children}</span>
          </span>
        </>
      )}
    </NavLink>
  );
}

type AudienceId = NavAudience['id'];

function AudienceTabs({ value, onChange }: { value: AudienceId; onChange: (a: AudienceId) => void }) {
  const short: Record<AudienceId, string> = { owners: 'Owners', developers: 'Developers', players: 'Players' };
  return (
    <div role="tablist" aria-label="Guides for" className="mx-[14px] grid grid-cols-3 gap-1 rounded-lg bg-fill-1 p-1">
      {manifest.audiences.map((a) => (
        <button
          key={a.id}
          role="tab"
          type="button"
          aria-selected={a.id === value}
          title={a.title}
          onClick={() => onChange(a.id)}
          className={cn(
            'pressable h-7 cursor-pointer rounded-md pointer-coarse:h-10 text-[12px] font-semibold transition-colors',
            a.id === value ? 'bg-fill-3 text-fg' : 'text-fg-3 hover:text-fg-2',
          )}
        >
          {short[a.id]}
        </button>
      ))}
    </div>
  );
}

function DocsNav({ audience, setAudience, onNavigate }: { audience: AudienceId; setAudience: (a: AudienceId) => void; onNavigate?: () => void }) {
  const current = manifest.audiences.find((a) => a.id === audience) ?? manifest.audiences[0]!;
  return (
    <nav aria-label="Documentation" className="pb-8">
      <NavRow to="/docs" end onNavigate={onNavigate}>
        Home
      </NavRow>
      <div className="mt-4">
        <AudienceTabs value={current.id} onChange={setAudience} />
      </div>
      <GroupLabel className="pt-4 pb-1 pl-[22px] normal-case tracking-normal text-[12px] text-fg-3">{current.title}</GroupLabel>
      {current.sections.map((s) => (
        <div key={s.title} className="mt-3">
          <GroupLabel className="pb-1 pl-[22px]">{s.title}</GroupLabel>
          {s.pages.map((p) => (
            <NavRow key={p.url} to={p.url} end onNavigate={onNavigate}>
              {p.title}
            </NavRow>
          ))}
        </div>
      ))}
      <div className="mt-6 border-t border-line pt-5">
        <GroupLabel className="pb-1 pl-[22px]">Reference</GroupLabel>
        <NavRow to="/docs/reference" end onNavigate={onNavigate} icon={BookOpen}>
          Overview
        </NavRow>
        {manifest.referenceKinds.slice(0, 6).map((k) => (
          <NavRow key={k.kind} to={`/docs/reference/${k.kind}`} onNavigate={onNavigate}>
            <span className="pl-6">{k.title}</span>
          </NavRow>
        ))}
        <NavRow to="/docs/natives" onNavigate={onNavigate} icon={Cpu}>
          Game natives
        </NavRow>
        <NavRow to="/docs/catalog" onNavigate={onNavigate} icon={Boxes}>
          Game catalog
        </NavRow>
        {manifest.extra.map((p) => (
          <NavRow key={p.url} to={p.url} end onNavigate={onNavigate} icon={Sparkles}>
            {p.title}
          </NavRow>
        ))}
      </div>
    </nav>
  );
}

function SearchButton({ onClick, className }: { onClick: () => void; className?: string }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn('pressable flex h-9 w-full max-w-[420px] cursor-pointer items-center gap-2.5 rounded-md border border-line bg-fill-1 px-3 text-left text-body text-fg-4 hover:border-line-2 hover:text-fg-3', className)}
    >
      <Search className="size-4 shrink-0" strokeWidth={1.75} />
      <span className="flex-1 truncate">Search guides, functions, natives…</span>
      <kbd className="hidden rounded border border-line-2 px-1.5 font-sans text-[11px] text-fg-4 sm:inline">Ctrl K</kbd>
    </button>
  );
}

function audienceFor(pathname: string): AudienceId | undefined {
  const guide = guideByPath(pathname.replace(/^\/docs\/?/, ''));
  const a = guide?.audience;
  return a === 'owners' || a === 'developers' || a === 'players' ? a : undefined;
}

export function DocsLayout() {
  const location = useLocation();
  const [audience, setAudience] = useState<AudienceId>(() => audienceFor(location.pathname) ?? 'developers');
  const [searching, setSearching] = useState(false);
  const [menu, setMenu] = useState(false);

  useEffect(() => {
    const a = audienceFor(location.pathname);
    if (a) setAudience(a);
    setMenu(false);
    if (!location.hash) window.scrollTo(0, 0);
  }, [location.pathname, location.hash]);

  useEffect(() => clearDocMeta, []);

  // The menu closes when the window grows wide enough for the sidebar (as the portal's does).
  useEffect(() => {
    const wide = window.matchMedia('(min-width: 1024px)');
    const close = () => wide.matches && setMenu(false);
    wide.addEventListener('change', close);
    return () => wide.removeEventListener('change', close);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSearching(true);
      } else if (e.key === '/' && !(e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement)) {
        e.preventDefault();
        setSearching(true);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  return (
    <div className={cn('min-h-dvh bg-page lg:pt-16', SIDEBAR_PAD)}>
      {/* Wide screens: the bar over everything. */}
      <header className="fixed inset-x-0 top-0 z-30 hidden h-16 items-center gap-6 border-b border-line bg-page/85 pr-8 pl-4 backdrop-blur-md lg:flex">
        <Link to="/docs" aria-label="ROME VI Docs" className={cn('shrink-0 rounded-md', SIDEBAR)}>
          <DocsMark />
        </Link>
        <SearchButton onClick={() => setSearching(true)} />
        <nav aria-label="Elsewhere" className="ml-auto flex items-center gap-[34px]">
          <NavLink to="/docs/natives" className={({ isActive }) => cn('font-display text-[14px] font-bold tracking-[0.1em] uppercase transition-colors', isActive ? 'text-fg' : 'text-fg-3 hover:text-fg-2')}>
            Natives
          </NavLink>
          <NavLink to="/docs/reference" className={({ isActive }) => cn('font-display text-[14px] font-bold tracking-[0.1em] uppercase transition-colors', isActive ? 'text-fg' : 'text-fg-3 hover:text-fg-2')}>
            Reference
          </NavLink>
          <Link to="/browse" className="font-display text-[14px] font-bold tracking-[0.1em] text-fg-3 uppercase transition-colors hover:text-fg-2">
            Portal
          </Link>
        </nav>
      </header>

      <aside className={cn('fixed top-16 bottom-0 left-0 hidden flex-col overflow-y-auto border-r border-line pt-5 lg:flex', SIDEBAR)}>
        <DocsNav audience={audience} setAudience={setAudience} />
      </aside>

      {/* Phones and tablets: a bar with the mark, the search and the menu. */}
      <header className="sticky top-0 z-30 flex h-[calc(3.5rem+env(safe-area-inset-top))] items-center justify-between gap-2 border-b border-line bg-page/85 pt-[env(safe-area-inset-top)] pr-[max(8px,env(safe-area-inset-right))] pl-[max(16px,env(safe-area-inset-left))] backdrop-blur-md lg:hidden">
        <Link to="/docs" aria-label="ROME VI Docs" className="rounded-md">
          <DocsMark />
        </Link>
        <div className="flex items-center gap-1">
          <button type="button" onClick={() => setSearching(true)} aria-label="Search" className="pressable grid size-9 pointer-coarse:size-11 cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg">
            <Search className="size-5" strokeWidth={1.75} />
          </button>
          <Dialog.Root open={menu} onOpenChange={setMenu}>
            <Dialog.Trigger className="pressable grid size-9 pointer-coarse:size-11 cursor-pointer place-items-center rounded-md text-fg-2 hover:bg-fill-2 hover:text-fg" aria-label="Open menu">
              <MenuIcon className="size-5" strokeWidth={1.75} />
            </Dialog.Trigger>
            <Dialog.Portal>
              <Dialog.Backdrop className="backdrop-motion fixed inset-0 z-40 bg-black/45" />
              <Dialog.Popup className="sheet-motion fixed inset-y-0 left-0 z-50 flex w-[min(300px,88vw)] flex-col border-r border-line bg-ground pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] focus:outline-none">
                <Dialog.Title className="sr-only">Documentation menu</Dialog.Title>
                <div className="flex h-14 shrink-0 items-center justify-between pr-2 pl-4">
                  <DocsMark />
                  <Dialog.Close className="grid size-9 pointer-coarse:size-11 cursor-pointer place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg" aria-label="Close menu">
                    <X className="size-4" />
                  </Dialog.Close>
                </div>
                <div className="min-h-0 flex-1 overflow-y-auto pt-2">
                  <DocsNav audience={audience} setAudience={setAudience} onNavigate={() => setMenu(false)} />
                </div>
                <div className="border-t border-line px-[22px] py-3">
                  <Link to="/browse" className="flex min-h-9 items-center gap-1 text-secondary text-fg-3 hover:text-fg pointer-coarse:min-h-11">
                    The portal <ChevronRight className="size-3.5" />
                  </Link>
                </div>
              </Dialog.Popup>
            </Dialog.Portal>
          </Dialog.Root>
        </div>
      </header>

      <main className="w-full px-5 pb-20 sm:px-10">
        <div key={location.pathname} className="page-enter">
          <Outlet />
        </div>
      </main>
      <SearchDialog open={searching} onOpenChange={setSearching} />
    </div>
  );
}
