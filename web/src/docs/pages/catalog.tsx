import { keepPreviousData, useQuery, useQueryClient } from '@tanstack/react-query';
import { Boxes, Car, Crosshair, Cylinder, Layers, MapPin, PackageSearch, Palette, Search, Shapes, Shirt, Sparkles, User } from 'lucide-react';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Link, useParams, useSearchParams } from 'react-router';
import { Badge } from '@/components/ui/badge';
import { Empty } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { Pagination } from '@/components/ui/pagination';
import { Switch } from '@/components/ui/switch';
import { ApiError } from '@/lib/api';
import { cn } from '@/lib/cn';
import { useDebounced } from '@/lib/use-debounced';
import { CodeBox, CopyValue, Crumbs, DOC_COLUMN, DocsNotFound, LoadFailed, PageSkeleton, PageTitle, PartTitle } from '../components';
import { CATALOG_SECTIONS, preloadPages, type CatalogKindSpec } from '../catalog-kinds';
import { pageSearch, readListState, withFilter, withPage } from '../catalog-state';
import { catalogKind, catalogSlug, encodeName, fetchCatalogEntry, fetchCatalogPage, isFiltered, lookupCatalogKey, manifest, searchCatalog, type CatalogFilters } from '../data';
import { joaat, modelKey } from '../hashes';
import { useDocMeta } from '../meta';
import type { CatalogEntry, CatalogKindInfo, CatalogPage, CatalogRow } from '../types';
import { Wardrobe, WornBy } from './wardrobe';

/*
 * The game catalog: every kind (vehicles, weapons, weapon specs, peds, clothing, objects, the
 * blip and marker kinds, and any kind the data adds) as one paged list. Browsing loads the kind's static page files; a query or a filter
 * asks the API, which searches the whole kind. The pages next to the one shown are loaded ahead.
 * Until a catalog is synced the pages say it is coming.
 */

const ICONS: Record<string, typeof Car> = {
  vehicles: Car,
  weapons: Crosshair,
  weapon_specs: Shapes,
  peds: User,
  objects: Boxes,
  clothing: Shirt,
  blip_icons: MapPin,
  blip_styles: Layers,
  blip_modifiers: Sparkles,
  blip_colors: Palette,
  marker_types: Cylinder,
  marker_colors: Palette,
};

/** How long typing waits before it searches. */
const TYPING_MS = 300;

/** VC_SPORT_CLASSIC → Sport classic; group_rifle → Rifle. */
export function prettyClass(value: string | undefined) {
  if (!value) return '';
  const s = value.replace(/^(VC_|group_)/, '').replace(/_/g, ' ').toLowerCase();
  return s.charAt(0).toUpperCase() + s.slice(1);
}

function title(e: CatalogRow) {
  return e.display_name || e.name || e.hash;
}

/** A `character` as the page says it: Unknown is whose it is, not a name. */
export function characterLabel(value: string) {
  return value === 'Unknown' ? 'Character unknown' : value;
}

/** Peds: how many have a wardrobe, with their outfits and the pieces those hold; nothing for other kinds. */
export function WardrobesNote({ info }: { info: CatalogKindInfo }) {
  const w = info.wardrobes;
  if (!w) return null;
  return (
    <p className="mt-2 text-secondary text-fg-3">
      {w.peds.toLocaleString('en')} have a wardrobe: {w.outfits.toLocaleString('en')} outfits in all ({w.named.toLocaleString('en')} with a name, the others known by their hash), holding {w.pieces.toLocaleString('en')} pieces. A ped’s page lists its outfits and what each is made of.
    </p>
  );
}

/** How many of a kind are known by their key only, and how scripts use them; nothing when none are. */
export function KeyOnlyNote({ info }: { info: CatalogKindInfo }) {
  const unnamed = info.count - info.named;
  if (unnamed <= 0) return null;
  return (
    <p className="mt-2 text-secondary text-fg-3">
      {info.named.toLocaleString('en')} have a name. The other {unnamed.toLocaleString('en')} are known by their key only: {info.section === 'game' ? 'the game holds no name for them' : 'their names are not known'}, so the list shows them after the named ones, and scripts use them by their {info.note === 'model' ? 'model key' : 'hash'}.
    </p>
  );
}

const hashLink = 'font-mono text-fg-2 underline decoration-line underline-offset-2 hover:text-fg';

/** `A`, `A and B`, `A, B and C`. */
function joinWords(items: ReactNode[]) {
  return items.flatMap((item, i) => (i === 0 ? [item] : [i === items.length - 1 ? ' and ' : ', ', item]));
}

/** The one line each catalog page carries: which value natives take. */
function HashNote({ note, takes }: { note: CatalogKindSpec['note']; takes?: string[] }) {
  if (note === 'model') {
    return (
      <p className="text-secondary text-fg-3">
        <b className="font-semibold text-fg-2">Model key</b> is the 64-bit key models go by: scripts give the name, or{' '}
        <Link to="/docs/reference/class/Hash#function-Model" className={hashLink}>
          Hash.Model(name)
        </Link>
        .{' '}
        <Link to="/docs/reference/class/Hash#function-Of" className={hashLink}>
          Hash.Of(name)
        </Link>{' '}
        gives the 32-bit name hash (<b className="font-semibold text-fg-2">JOAAT</b>), which model natives don’t take.
      </p>
    );
  }
  return (
    <p className="text-secondary text-fg-3">
      <b className="font-semibold text-fg-2">Hash</b> is the 32-bit JOAAT of the name (
      <Link to="/docs/reference/class/Hash#function-Of" className={hashLink}>
        Hash.Of(name)
      </Link>
      )
      {note === 'weapon' ? (
        ', the value weapon natives take; they take the name too.'
      ) : takes?.length ? (
        <>
          , the value{' '}
          {joinWords(
            takes.map((n) => (
              <Link key={n} to={`/docs/natives/${n}`} className="font-mono text-fg-2 hover:text-fg hover:underline">
                {n}
              </Link>
            )),
          )}{' '}
          {takes.length === 1 ? 'takes; it takes' : 'take; they take'} the name too.
        </>
      ) : (
        '.'
      )}
    </p>
  );
}

function Credits() {
  return (
    <footer className="mt-14 border-t border-line pt-4 text-caption leading-relaxed text-fg-4">
      Names, keys, classes, colours and pictures are read from the game{manifest.catalog?.gameBuild ? ` (${manifest.catalog.gameBuild})` : ''}; pictures © Rockstar Games. Vehicle, weapon and ped stats come from{' '}
      <a href="https://github.com/DurtyFree/gta-vi-data-dumps" target="_blank" rel="noopener noreferrer" className="underline hover:text-fg-3">
        DurtyFree’s GTA VI data dumps
      </a>
      . Some vehicle names come from{' '}
      <a href="https://github.com/NotHGM/gta6-hash-database" target="_blank" rel="noopener noreferrer" className="underline hover:text-fg-3">
        NotHGM’s gta6-hash-database
      </a>{' '}
      (MIT License, Copyright © 2026 NotHGM).
    </footer>
  );
}

function ComingSoon() {
  return (
    <Empty icon={PackageSearch} title="Coming soon">
      The catalog of the game’s vehicles, weapons, peds, clothing, objects, blips and markers, with their names and keys, is on its way.
    </Empty>
  );
}

/* /docs/catalog */

export function CatalogHome() {
  useDocMeta('Game catalog', 'GTA VI’s vehicles, weapons, peds, clothing, objects, blips and markers: names, model keys and hashes ready to copy for ROME VI scripts.', '/docs/catalog');
  const catalog = manifest.catalog;
  const notes = new Set(catalog?.kinds.map((k) => k.note));
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { label: 'Game catalog' }]} />
      <PageTitle title="Game catalog" lead="The game’s vehicles, weapons, peds, clothing and objects, its blips and its markers: their names, and the keys scripts pass to natives, ready to copy." />
      {!catalog ? (
        <ComingSoon />
      ) : (
        <>
          {CATALOG_SECTIONS.map((section) => {
            const kinds = catalog.kinds.filter((k) => k.section === section.id);
            if (kinds.length === 0) return null;
            return (
              <section key={section.id} aria-labelledby={`catalog-${section.id}`}>
                {section.id !== 'game' && (
                  <>
                    <PartTitle id={`catalog-${section.id}`}>{section.title}</PartTitle>
                    <p className="-mt-1 mb-3 text-secondary text-fg-3">{section.lead}</p>
                  </>
                )}
                <div className="grid gap-3 sm:grid-cols-2">
                  {kinds.map((k) => (
                    <KindCard key={k.kind} info={k} />
                  ))}
                </div>
              </section>
            );
          })}
          <div className="mt-8 space-y-2 rounded-lg border border-line p-4">
            {(['model', 'weapon', 'hash'] as const)
              .filter((n) => notes.has(n) && !(n === 'hash' && notes.has('weapon')))
              .map((n) => (
                <HashNote key={n} note={n} />
              ))}
          </div>
          <Credits />
        </>
      )}
    </div>
  );
}

function KindCard({ info: k }: { info: CatalogKindInfo }) {
  const Icon = ICONS[k.kind] ?? Boxes;
  return (
    <Link to={`/docs/catalog/${k.kind}`} className="group flex gap-4 rounded-lg border border-line p-4 transition-colors hover:border-line-2 hover:bg-fill-1">
      <Icon className="mt-0.5 size-5 shrink-0 text-fg-3" strokeWidth={1.75} />
      <span className="min-w-0">
        <span className="flex items-baseline gap-2">
          <span className="font-display text-lead font-semibold text-fg group-hover:text-accent-fg">{k.title}</span>
          <span className="text-caption text-fg-4 tabular-nums">{k.count.toLocaleString('en')}</span>
        </span>
        {k.images > 0 && <span className="block text-secondary text-fg-3">{k.images.toLocaleString('en')} with a picture</span>}
        {k.wardrobes && (
          <span className="block text-secondary text-fg-3">
            {k.wardrobes.peds.toLocaleString('en')} with a wardrobe, {k.wardrobes.outfits.toLocaleString('en')} outfits
          </span>
        )}
        {k.named < k.count && (
          <span className="block text-secondary text-fg-3">
            {k.named.toLocaleString('en')} named, {(k.count - k.named).toLocaleString('en')} known by their key only
          </span>
        )}
      </span>
    </Link>
  );
}

/* /docs/catalog/:kind */

export function CatalogKindPage() {
  const { kind = '' } = useParams();
  const info = catalogKind(kind);
  useDocMeta(info?.title ?? 'Game catalog', info ? `All ${info.count.toLocaleString('en')} GTA VI ${info.title.toLowerCase()}: names, ${info.classes.length > 0 ? 'classes and ' : ''}keys for ROME VI scripts.` : '', `/docs/catalog/${kind}`);
  if (!manifest.catalog) {
    return (
      <div className={DOC_COLUMN}>
        <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }]} />
        <ComingSoon />
      </div>
    );
  }
  if (!info) return <DocsNotFound what="part of the catalog" />;
  return <CatalogList key={info.kind} info={info} />;
}

/** The query cache's key of a page: by kind, by where it comes from, by what narrows it. */
export function catalogQueryKey(kind: string, filters: CatalogFilters | null, page: number) {
  return filters ? ['catalog', kind, 'search', filters.q.trim(), filters.class, filters.character, filters.pictures, page] : ['catalog', kind, 'pages', page];
}

/** Loads a page: a static file without filters, the API with them (a names kind's exact key from its lookup files). */
export async function loadCatalogPage(info: CatalogKindInfo, filters: CatalogFilters | null, page: number, signal?: AbortSignal): Promise<CatalogPage> {
  if (!filters) return fetchCatalogPage(info, page, signal);
  if (!filters.class && !filters.character && !filters.pictures) {
    const name = await lookupCatalogKey(info, filters.q, signal);
    if (name !== undefined) return { items: name && page === 1 ? [name] : [], total: name ? 1 : 0, page, pages: name ? 1 : 0 };
  }
  return searchCatalog(info, filters, page, signal);
}

/** A field the keyboard is typing into: arrow keys stay its own. */
export function typingIn(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false;
  return target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName);
}

/**
 * The search field's text. It is kept here as it is typed and written to the address, which
 * follows a moment later: a field that showed the address would lose the keys typed before it
 * caught up. When the address changes on its own (Back, a link), the field takes it.
 */
export function useFieldText(inAddress: string, write: (value: string) => void) {
  const [text, setText] = useState(inAddress);
  const written = useRef<string[]>([]);
  useEffect(() => {
    const at = written.current.indexOf(inAddress);
    if (at >= 0) {
      written.current.splice(0, at + 1);
      return;
    }
    written.current = [];
    setText(inAddress);
  }, [inAddress]);
  const type = (value: string) => {
    written.current.push(value);
    setText(value);
    write(value);
  };
  return [text, type] as const;
}

function CatalogList({ info }: { info: CatalogKindInfo }) {
  const [params, setParams] = useSearchParams();
  const { page, filters: typed } = readListState(params);
  const q = useDebounced(typed.q, TYPING_MS);
  const narrowed = useMemo<CatalogFilters | null>(() => {
    const f = { q, class: typed.class, character: typed.character, pictures: typed.pictures };
    return isFiltered(f) ? f : null;
  }, [q, typed.class, typed.character, typed.pictures]);
  const queryClient = useQueryClient();
  // Without filters the page count is known: a page past the end shows the last.
  const shown = narrowed ? page : Math.min(page, info.pages);
  const result = useQuery({
    queryKey: catalogQueryKey(info.kind, narrowed, shown),
    queryFn: ({ signal }) => loadCatalogPage(info, narrowed, shown, signal),
    staleTime: Infinity,
    gcTime: 10 * 60_000,
    placeholderData: keepPreviousData,
    retry: (count, error) => count < 1 && !(error instanceof ApiError && error.status >= 400 && error.status < 500),
  });
  const data = result.data;
  const settled = result.isSuccess && !result.isPlaceholderData;
  const pages = data?.pages ?? info.pages;

  // A page out of range: the last one, and the address corrected.
  useEffect(() => {
    const last = narrowed ? (settled && data ? data.pages : 0) : info.pages;
    if (last > 0 && page > last) setParams((p) => withPage(p, last), { replace: true });
  }, [page, settled, data, info.pages, narrowed, setParams]);

  // Once the page has arrived: the next three, the first and the last, loaded ahead.
  useEffect(() => {
    if (!settled || !data) return;
    for (const n of preloadPages(shown, data.pages)) {
      void queryClient.prefetchQuery({ queryKey: catalogQueryKey(info.kind, narrowed, n), queryFn: ({ signal }) => loadCatalogPage(info, narrowed, n, signal), staleTime: Infinity, gcTime: 10 * 60_000 });
    }
  }, [settled, shown, data, info, narrowed, queryClient]);

  // A new query or filter: what is still loading for the previous one is dropped.
  useEffect(() => {
    if (!narrowed) return;
    const prefix = catalogQueryKey(info.kind, narrowed, 0).slice(0, -1);
    return () => void queryClient.cancelQueries({ queryKey: prefix, predicate: (query) => query.state.fetchStatus === 'fetching' });
  }, [narrowed, info.kind, queryClient]);

  const go = (n: number) => setParams((p) => withPage(p, n));
  const set = (key: 'q' | 'class' | 'character' | 'pictures', value: string | boolean) => setParams((p) => withFilter(p, key, value), { replace: true });
  const [text, type] = useFieldText(typed.q, (value) => set('q', value));

  // Left and Right turn the page, unless a field has the keyboard.
  const turn = useRef({ shown, pages, go });
  turn.current = { shown, pages, go };
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || typingIn(e.target)) return;
      const { shown: at, pages: count, go: to } = turn.current;
      if (e.key === 'ArrowLeft' && at > 1) to(at - 1);
      else if (e.key === 'ArrowRight' && at < count) to(at + 1);
      else return;
      e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // A new page: the list's top comes into view.
  const top = useRef<HTMLDivElement>(null);
  const firstPage = useRef(shown);
  useEffect(() => {
    if (firstPage.current === shown) return;
    firstPage.current = -1;
    top.current?.scrollIntoView?.({ block: 'start' });
  }, [shown]);

  const noun = info.title.toLowerCase();
  const status = !data
    ? 'Loading…'
    : data.total === 0
      ? 'Nothing matches.'
      : `Page ${shown.toLocaleString('en')} of ${data.pages.toLocaleString('en')} · ${narrowed ? `${data.total.toLocaleString('en')} of ${info.count.toLocaleString('en')}` : info.count.toLocaleString('en')} ${noun}`;
  const to = (n: number) => ({ search: pageSearch(params, n) });

  return (
    <div className="mx-auto w-full max-w-[1120px]">
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }, { label: info.title }]} />
      <PageTitle
        title={info.title}
        lead={
          <>
            {info.about && <p className="mb-2 text-secondary text-fg-2">{info.about}</p>}
            <HashNote note={info.note} takes={info.takes} />
            <KeyOnlyNote info={info} />
            <WardrobesNote info={info} />
          </>
        }
      />
      <div className="sticky top-14 z-10 -mx-5 flex flex-col gap-3 border-b border-line bg-page/90 px-5 py-3 backdrop-blur-md sm:-mx-10 sm:flex-row sm:items-center sm:px-10 lg:top-16">
        <div className="relative min-w-0 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input
            type="search"
            value={text}
            onChange={(e) => type(e.target.value)}
            maxLength={64}
            placeholder={info.entries === 'none' ? 'A name (chair, barrier…) or a key (0x…)' : 'Name, class or hash (0x…)'}
            aria-label={`Search ${noun}`}
            className="pl-9"
          />
        </div>
        {(info.classes.length > 1 || info.characters.length > 0 || (info.images > 0 && info.rows === 'cards')) && (
          <div className="flex flex-wrap items-center gap-3">
            {info.characters.length > 0 && <Select label="Character" value={typed.character} onChange={(v) => set('character', v)} all="Every character" options={info.characters.map((c) => [c.value, characterLabel(c.value)])} />}
            {info.classes.length > 1 && (
              <Select
                label="Class"
                value={typed.class}
                onChange={(v) => set('class', v)}
                all="Every class"
                options={[...info.classes].sort((a, b) => prettyClass(a.value).localeCompare(prettyClass(b.value))).map((c) => [c.value, prettyClass(c.value)])}
              />
            )}
            {info.images > 0 && info.rows === 'cards' && (
              <label className="flex shrink-0 cursor-pointer items-center gap-2 text-secondary text-fg-2">
                <Switch checked={typed.pictures} onCheckedChange={(v) => set('pictures', v)} label="With a picture only" />
                Pictures
              </label>
            )}
          </div>
        )}
      </div>
      <div ref={top} className="scroll-mt-40 lg:scroll-mt-44" />
      <div className="flex flex-col gap-3 py-3 sm:flex-row sm:items-center sm:justify-between">
        <p className="text-caption text-fg-4" aria-live="polite" aria-atomic="true">
          {status}
        </p>
        <Pagination page={shown} pages={pages} to={to} onGo={go} />
      </div>
      {result.isPending ? (
        <PageSkeleton />
      ) : !data ? (
        <LoadFailed error={result.error} />
      ) : data.items.length === 0 ? (
        <p className="py-10 text-center text-body text-fg-3">{data.total === 0 ? 'Nothing matches.' : 'No entries on this page.'}</p>
      ) : (
        <div className={cn('transition-opacity duration-150', result.isPlaceholderData && 'opacity-60')} aria-busy={result.isFetching || undefined}>
          {info.rows === 'names' ? <NameRows info={info} items={data.items} /> : <Cards info={info} items={data.items as CatalogRow[]} />}
        </div>
      )}
      {data && data.pages > 1 && <Pagination page={shown} pages={pages} to={to} onGo={go} label="Pagination, at the end of the list" className="mt-6" />}
      <Credits />
    </div>
  );
}

function Select({ label, value, onChange, all, options }: { label: string; value: string; onChange: (value: string) => void; all: string; options: [string, string][] }) {
  return (
    <select
      value={value}
      onChange={(e) => onChange(e.target.value)}
      aria-label={label}
      className="h-9 min-w-0 flex-1 cursor-pointer rounded-md border border-line bg-fill-1 px-2.5 text-body text-fg hover:border-line-2 sm:w-[200px] sm:flex-none pointer-coarse:h-11"
    >
      <option value="">{all}</option>
      {options.map(([v, text]) => (
        <option key={v} value={v}>
          {text}
        </option>
      ))}
    </select>
  );
}

/** `ff74a6ff` → `#ff74a6ff`, or nothing for a value that is not 8 hex digits. */
export function swatchColour(value: string | undefined) {
  return value && /^[0-9a-f]{8}$/i.test(value) ? `#${value}` : undefined;
}

/** A colour's tile: the colour over a checkerboard, so its alpha shows. */
function SwatchTile({ value, className }: { value: string; className?: string }) {
  return (
    <div className={cn('overflow-hidden rounded-md bg-[repeating-conic-gradient(#808080_0%_25%,#c0c0c0_0%_50%)] bg-[length:16px_16px]', className)}>
      <div className="size-full" style={{ backgroundColor: value }} />
    </div>
  );
}

function Thumb({ entry, info, className }: { entry: CatalogRow; info: CatalogKindSpec; className?: string }) {
  const Icon = ICONS[info.kind] ?? Boxes;
  const glyph = info.picture === 'glyph';
  const colour = swatchColour(entry.swatch);
  if (info.picture === 'swatch' && colour) return <SwatchTile value={colour} className={className} />;
  return (
    <div className={cn('relative grid place-items-center overflow-hidden rounded-md', glyph ? 'bg-ground' : 'bg-fill-1', className)}>
      {colour && <span className="absolute right-2 bottom-2 size-3 rounded-full ring-1 ring-white/30" style={{ backgroundColor: colour }} title={`Colour ${colour}`} />}
      {entry.image ? (
        <img src={entry.image} alt="" loading="lazy" decoding="async" className={cn('object-contain', glyph ? 'size-16 [image-rendering:pixelated]' : 'size-full p-2')} />
      ) : (
        <Icon className="size-7 text-fg-4" strokeWidth={1.25} />
      )}
    </div>
  );
}

function Cards({ info, items }: { info: CatalogKindInfo; items: CatalogRow[] }) {
  return (
    <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
      {items.map((e) => (
        <li key={e.name ?? e.hash}>
          <Link to={`/docs/catalog/${info.kind}/${catalogSlug(e)}`} className="group flex h-full flex-col gap-2 rounded-lg border border-line p-2.5 transition-colors hover:border-line-2 hover:bg-fill-1">
            <Thumb entry={e} info={info} className="aspect-[2/1] w-full" />
            <span className="min-w-0 px-0.5">
              <span className={cn('block truncate text-body text-fg group-hover:text-accent-fg', !e.display_name && 'font-mono text-[13px]')}>{title(e)}</span>
              <span className="block truncate text-caption text-fg-3">{[e.display_name ? e.name : null, e.character && characterLabel(e.character), prettyClass(e.class)].filter(Boolean).join(' · ') || ' '}</span>
              <code className="block truncate font-mono text-[11px] text-fg-4">{e.hash}</code>
            </span>
          </Link>
        </li>
      ))}
    </ul>
  );
}

function NameRows({ info, items }: { info: CatalogKindInfo; items: (CatalogRow | string)[] }) {
  return (
    <ul className="divide-y divide-line rounded-lg border border-line">
      {items.map((item) =>
        typeof item === 'string' ? (
          <NameRow key={item} name={item} />
        ) : info.entries !== 'none' ? (
          <EntryRow key={item.name ?? item.hash} info={info} entry={item} />
        ) : (
          <NameRow key={item.name ?? item.hash} name={item.name ?? ''} hash={item.hash} joaat={item.joaat} />
        ),
      )}
    </ul>
  );
}

/** A row of a kind of full entries: its name (or label), whose it is and its class, linked to its page; and its keys. */
function EntryRow({ info, entry }: { info: CatalogKindInfo; entry: CatalogRow }) {
  const about = [entry.character && characterLabel(entry.character), prettyClass(entry.class)].filter(Boolean).join(' · ');
  return (
    <li className="flex flex-col gap-1.5 px-3 py-2.5 sm:flex-row sm:items-center sm:gap-3">
      <Link to={`/docs/catalog/${info.kind}/${catalogSlug(entry)}`} className="group min-w-0 flex-1">
        <span className={cn('block truncate text-fg group-hover:text-accent-fg', entry.display_name ? 'text-body' : 'font-mono text-[13px]')}>{title(entry)}</span>
        {about && <span className="block truncate text-caption text-fg-3">{about}</span>}
      </Link>
      <span className="flex flex-wrap gap-1.5">
        <CopyValue value={entry.hash} label={info.note === 'model' ? 'Key' : 'Hash'} />
        {entry.joaat && <CopyValue value={entry.joaat} label="JOAAT" />}
      </span>
    </li>
  );
}

/** A name and its two keys: worked out from the name unless the row carries them. */
function NameRow({ name, hash, joaat: given }: { name: string; hash?: string; joaat?: string }) {
  const key = useMemo(() => hash ?? modelKey(name), [name, hash]);
  const nameHash = useMemo(() => given ?? joaat(name), [name, given]);
  return (
    <li className="flex flex-col gap-1.5 px-3 py-2.5 sm:flex-row sm:items-center sm:gap-3">
      <code className="min-w-0 flex-1 truncate font-mono text-[13px] text-fg">{name}</code>
      <span className="flex flex-wrap gap-1.5">
        <CopyValue value={key} label="Key" />
        <CopyValue value={nameHash} label="JOAAT" />
      </span>
    </li>
  );
}

/* /docs/catalog/:kind/:name */

/** Stats as rows: nested ones as `Outer › Inner`; a list as its values. */
export function flatten(value: unknown, prefix = ''): [string, string[]][] {
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    return Object.entries(value as Record<string, unknown>).flatMap(([k, v]) => flatten(v, prefix ? `${prefix} › ${k}` : k));
  }
  return [[prefix, Array.isArray(value) ? value.map(String) : [String(value)]]];
}

/** Where a stat's values link: an address per value, or none. */
export function statLinks(entry: CatalogEntry, key: string, count: number): (string | null)[] {
  const raw = entry.links?.[key];
  const list = raw === undefined ? [] : Array.isArray(raw) ? raw : [raw];
  return Array.from({ length: count }, (_, i) => {
    const to = list[i];
    if (!to) return null;
    const [kind, rest = ''] = to.split(/\/(.*)/s);
    if (!rest && to.includes('?')) return `/docs/catalog/${to}`;
    return `/docs/catalog/${kind}/${encodeName(rest)}`;
  });
}

function StatValue({ values, links }: { values: string[]; links: (string | null)[] }) {
  return (
    <>
      {values.map((v, i) => (
        <span key={i}>
          {i > 0 && ', '}
          {links[i] ? (
            <Link to={links[i]} className="text-accent-fg hover:underline">
              {v}
            </Link>
          ) : (
            v
          )}
        </span>
      ))}
    </>
  );
}

function usage(info: CatalogKindSpec, e: CatalogEntry): { code: string; note: ReactNode } | null {
  if (!info.use) return null;
  const use = info.use;
  if (use.kind === 'code') {
    // A name is passed as it is (natives hash it); one known by its key only, as its hash.
    const key = e.name ? `'${e.name}'` : e.hash;
    return { code: use.code.replaceAll('{key}', key), note: e.name ? use.note : `${use.note} Its name is not known, so the example passes its hash.` };
  }
  if (!e.name) {
    // Known by its key only: a kind used by hash still is.
    if (use.kind !== 'hash') return null;
    return { code: `local hash = ${e.hash} -- its name is not known`, note: 'The game holds no name for it, so scripts use its hash: the number Hash.Of would give for its name.' };
  }
  if (use.kind === 'create') {
    return {
      code: `Command.Register('spawn', function(player)\n    if not player then return end\n    ${use.class}.Create('${e.name}', player:GetPosition())\nend)`,
      note: (
        <>
          A shared one, every game shows it:{' '}
          <Link to={`/docs/reference/class/${use.class}#function-Create`} className="font-mono text-accent-fg hover:underline">
            {use.class}.Create
          </Link>
          . Natives that take a model take the name too.
        </>
      ),
    };
  }
  if (use.kind === 'give-weapon') {
    return {
      code: `Player.OnSpawned(function(player)\n    player:GiveWeapon('${e.name}')\nend)`,
      note: (
        <>
          The server keeps the weapon it gives:{' '}
          <Link to="/docs/reference/class/Player#method-GiveWeapon" className="font-mono text-accent-fg hover:underline">
            player:GiveWeapon
          </Link>
          .
        </>
      ),
    };
  }
  return { code: `local hash = Hash.Of('${e.name}') -- ${e.hash}`, note: use.note ?? 'Natives that take this hash take it as it is, or the name.' };
}

export function CatalogEntryPage() {
  const { kind = '', name = '' } = useParams();
  const info = catalogKind(kind);
  const cards = !!info && info.entries !== 'none';
  const { data: entry, error, isPending } = useQuery({ queryKey: ['catalog-entry', kind, name], queryFn: () => fetchCatalogEntry(info!, name), enabled: cards, staleTime: Infinity });
  useDocMeta(entry ? title(entry) : name, entry && info ? `${title(entry)} (${entry.name ?? entry.hash}), a GTA VI ${info.singular}: its ${info.note === 'model' ? 'model key and ' : ''}hashes for ROME VI scripts.` : '', `/docs/catalog/${kind}/${name}`);
  if (!info || !cards) return <DocsNotFound what="part of the catalog" />;
  if (isPending) return <PageSkeleton />;
  if (error) return <LoadFailed error={error} />;
  if (!entry) return <DocsNotFound what={info.singular} />;
  const stats = entry.stats ? flatten(entry.stats) : [];
  const use = usage(info, entry);
  const glyph = info.picture === 'glyph';
  const colour = swatchColour(entry.swatch);
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }, { to: `/docs/catalog/${kind}`, label: info.title }, { label: title(entry) }]} />
      <PageTitle title={title(entry)} mono={!entry.display_name}>
        {entry.class && <Badge>{prettyClass(entry.class)}</Badge>}
        {entry.character && <Badge>{characterLabel(entry.character)}</Badge>}
        {!entry.name && <Badge tone="warn">Known by its key only</Badge>}
      </PageTitle>
      {info.picture === 'swatch' && colour ? (
        <SwatchTile value={colour} className="mb-6 h-32 w-full border border-line" />
      ) : (
        entry.image && (
          <div className={cn('relative mb-6 grid place-items-center rounded-lg border border-line p-4', glyph ? 'bg-ground' : 'bg-fill-1')}>
            {colour && <span className="absolute right-3 bottom-3 size-5 rounded-full ring-1 ring-white/30" style={{ backgroundColor: colour }} title={`Colour ${colour}`} />}
            <img src={entry.image} alt={title(entry)} className={cn('object-contain', glyph ? 'size-32 [image-rendering:pixelated]' : 'max-h-[256px] w-auto max-w-full')} />
          </div>
        )
      )}
      <div className="flex flex-col items-start gap-2">
        {entry.name && <CopyValue value={entry.name} label="Name" />}
        <CopyValue value={entry.hash} label={info.note === 'model' ? 'Model key' : 'Hash'} />
        {entry.joaat && <CopyValue value={entry.joaat} label="JOAAT" />}
      </div>
      <div className="mt-4">
        <HashNote note={info.note} takes={info.takes} />
      </div>
      {use && (
        <>
          <PartTitle>Use it</PartTitle>
          <CodeBox code={use.code} label="Lua" />
          <p className="mt-2 text-secondary text-fg-3">{use.note}</p>
        </>
      )}
      {entry.wardrobe && Array.isArray(entry.wardrobe.outfits) && <Wardrobe wardrobe={entry.wardrobe} />}
      <WornBy entry={entry} />
      {stats.length > 0 && (
        <>
          <PartTitle>Data</PartTitle>
          <div className="doc-table">
            <table>
              <tbody>
                {stats.map(([k, v]) => (
                  <tr key={k}>
                    <td className="text-fg-3">{k}</td>
                    <td className="w-full font-mono text-[13px] break-all text-fg-2">
                      <StatValue values={v} links={statLinks(entry, k, v.length)} />
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
      {(entry.display_name_source || entry.image_via) && (
        <p className="mt-6 text-caption text-fg-4">
          {entry.display_name_source === 'nothgm-items' && 'Name from NotHGM’s gta6-hash-database (MIT). '}
          {entry.display_name_source === 'dll-cheat-list' && 'Name from the game’s own cheat list. '}
          {entry.image_via && `Picture of ${entry.image_via}.`}
        </p>
      )}
      <Credits />
    </div>
  );
}
