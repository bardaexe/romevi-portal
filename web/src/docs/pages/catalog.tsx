import { useQuery } from '@tanstack/react-query';
import { Boxes, Car, Crosshair, PackageSearch, Search, Shapes, User } from 'lucide-react';
import { useDeferredValue, useMemo, useState, type ReactNode } from 'react';
import { Link, useParams, useSearchParams } from 'react-router';
import { VirtuosoGrid } from 'react-virtuoso';
import { Badge } from '@/components/ui/badge';
import { Empty } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { Switch } from '@/components/ui/switch';
import { cn } from '@/lib/cn';
import { CodeBox, CopyValue, Crumbs, DOC_COLUMN, DocsNotFound, LoadFailed, PageSkeleton, PageTitle, PartTitle } from '../components';
import { catalogSlug, fetchDocFile, manifest, useDocFile } from '../data';
import { joaat, modelKey } from '../hashes';
import { useDocMeta } from '../meta';
import type { CatalogEntry, CatalogKindInfo } from '../types';

/*
 * The game catalog: vehicles, weapons, weapon specs and peds as grids with a page each, and the
 * 240,000 objects as a search over their names (loaded in chunks on the first search; their keys
 * are worked out from the names). Until a catalog is synced the pages say it is coming.
 */

const ICONS: Record<string, typeof Car> = { vehicles: Car, weapons: Crosshair, weapon_specs: Shapes, peds: User, objects: Boxes };
const MODEL_KINDS = new Set(['vehicles', 'peds', 'objects']);

/** VC_SPORT_CLASSIC → Sport classic; group_rifle → Rifle. */
export function prettyClass(value: string | undefined) {
  if (!value) return '';
  const s = value.replace(/^(VC_|group_)/, '').replace(/_/g, ' ').toLowerCase();
  return s.charAt(0).toUpperCase() + s.slice(1);
}

function title(e: CatalogEntry) {
  return e.display_name || e.name || e.hash;
}

/** The one line each catalog page carries: which value natives take. */
function HashNote({ kind }: { kind: string }) {
  if (MODEL_KINDS.has(kind)) {
    return (
      <p className="text-secondary text-fg-3">
        <b className="font-semibold text-fg-2">Model key</b> is the 64-bit key models go by: scripts give the name, or{' '}
        <Link to="/docs/reference/class/Hash#function-Model" className="font-mono text-fg-2 underline decoration-line underline-offset-2 hover:text-fg">
          Hash.Model(name)
        </Link>
        .{' '}
        <Link to="/docs/reference/class/Hash#function-Of" className="font-mono text-fg-2 underline decoration-line underline-offset-2 hover:text-fg">
          Hash.Of(name)
        </Link>{' '}
        gives the 32-bit name hash (<b className="font-semibold text-fg-2">JOAAT</b>), which model natives don’t take.
      </p>
    );
  }
  return (
    <p className="text-secondary text-fg-3">
      <b className="font-semibold text-fg-2">Hash</b> is the 32-bit JOAAT of the name (
      <Link to="/docs/reference/class/Hash#function-Of" className="font-mono text-fg-2 underline decoration-line underline-offset-2 hover:text-fg">
        Hash.Of(name)
      </Link>
      ), the value weapon natives take; they take the name too.
    </p>
  );
}

function Credits() {
  return (
    <footer className="mt-14 border-t border-line pt-4 text-caption leading-relaxed text-fg-4">
      Names, keys, classes and pictures are read from the game{manifest.catalog?.gameBuild ? ` (${manifest.catalog.gameBuild})` : ''}; pictures © Rockstar Games. Vehicle, weapon and ped stats come from{' '}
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
      The catalog of the game’s vehicles, weapons, peds and objects, with their names and keys, is on its way.
    </Empty>
  );
}

/* /docs/catalog */

export function CatalogHome() {
  useDocMeta('Game catalog', 'GTA VI’s vehicles, weapons, peds and objects: names, model keys and hashes ready to copy for ROME VI scripts.', '/docs/catalog');
  const catalog = manifest.catalog;
  const cards: { kind: string; title: string; count: number; note?: string }[] = catalog
    ? [...catalog.kinds.map((k) => ({ kind: k.kind, title: k.title, count: k.count, note: k.images ? `${k.images} with a picture` : undefined })), ...(catalog.objects ? [{ kind: 'objects', title: 'Objects', count: catalog.objects.count, note: 'names and keys, by search' }] : [])]
    : [];
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { label: 'Game catalog' }]} />
      <PageTitle title="Game catalog" lead="The game’s vehicles, weapons, peds and objects: their names, and the keys scripts pass to natives, ready to copy." />
      {!catalog ? (
        <ComingSoon />
      ) : (
        <>
          <div className="grid gap-3 sm:grid-cols-2">
            {cards.map((c) => {
              const Icon = ICONS[c.kind] ?? Boxes;
              return (
                <Link key={c.kind} to={`/docs/catalog/${c.kind}`} className="group flex gap-4 rounded-lg border border-line p-4 transition-colors hover:border-line-2 hover:bg-fill-1">
                  <Icon className="mt-0.5 size-5 shrink-0 text-fg-3" strokeWidth={1.75} />
                  <span className="min-w-0">
                    <span className="flex items-baseline gap-2">
                      <span className="font-display text-lead font-semibold text-fg group-hover:text-accent-fg">{c.title}</span>
                      <span className="text-caption text-fg-4 tabular-nums">{c.count.toLocaleString('en')}</span>
                    </span>
                    {c.note && <span className="block text-secondary text-fg-3">{c.note}</span>}
                  </span>
                </Link>
              );
            })}
          </div>
          <div className="mt-8 space-y-2 rounded-lg border border-line p-4">
            <HashNote kind="vehicles" />
            <HashNote kind="weapons" />
          </div>
          <Credits />
        </>
      )}
    </div>
  );
}

/* /docs/catalog/:kind */

export function CatalogKindPage() {
  const { kind = '' } = useParams();
  const info = manifest.catalog?.kinds.find((k) => k.kind === kind);
  useDocMeta(info?.title ?? 'Game catalog', info ? `All ${info.count.toLocaleString('en')} GTA VI ${info.title.toLowerCase()}: names, classes and keys for ROME VI scripts.` : '', `/docs/catalog/${kind}`);
  if (!manifest.catalog) {
    return (
      <div className={DOC_COLUMN}>
        <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }]} />
        <ComingSoon />
      </div>
    );
  }
  if (!info) return <DocsNotFound what="part of the catalog" />;
  return <KindGrid info={info} />;
}

function Thumb({ entry, kind, className }: { entry: CatalogEntry; kind: string; className?: string }) {
  const Icon = ICONS[kind] ?? Boxes;
  return (
    <div className={cn('grid place-items-center overflow-hidden rounded-md bg-fill-1', className)}>
      {entry.image ? <img src={entry.image} alt="" loading="lazy" decoding="async" className="size-full object-contain p-2" /> : <Icon className="size-7 text-fg-4" strokeWidth={1.25} />}
    </div>
  );
}

function KindGrid({ info }: { info: CatalogKindInfo }) {
  const { data, error, isPending } = useDocFile<CatalogEntry[]>(info.file);
  const [params, setParams] = useSearchParams();
  const query = params.get('q') ?? '';
  const klass = params.get('class') ?? '';
  const pictured = params.get('pictures') === '1';
  const deferred = useDeferredValue(query);
  const set = (key: string, value: string) => {
    const next = new URLSearchParams(params);
    if (value) next.set(key, value);
    else next.delete(key);
    setParams(next, { replace: true });
  };
  const classes = useMemo(() => [...new Set((data ?? []).map((e) => e.class).filter((c): c is string => !!c))].sort(), [data]);
  const list = useMemo(() => {
    const q = deferred.trim().toLowerCase();
    return (data ?? []).filter(
      (e) =>
        (!klass || e.class === klass) &&
        (!pictured || e.image) &&
        (!q || [e.name, e.display_name, e.hash, e.joaat].some((v) => v?.toLowerCase().includes(q))),
    );
  }, [data, deferred, klass, pictured]);

  return (
    <div className="mx-auto w-full max-w-[1120px]">
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }, { label: info.title }]} />
      <PageTitle title={info.title} lead={<HashNote kind={info.kind} />} />
      <div className="sticky top-14 z-10 -mx-5 flex flex-col gap-3 border-b border-line bg-page/90 px-5 py-3 backdrop-blur-md sm:-mx-10 sm:flex-row sm:items-center sm:px-10 lg:top-16">
        <div className="relative min-w-0 flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input type="search" value={query} onChange={(e) => set('q', e.target.value)} placeholder="Name or hash" aria-label={`Search ${info.title.toLowerCase()}`} className="pl-9" />
        </div>
        <div className="flex items-center gap-3">
          {classes.length > 1 && (
            <select
              value={klass}
              onChange={(e) => set('class', e.target.value)}
              aria-label="Class"
              className="h-9 min-w-0 flex-1 cursor-pointer rounded-md border border-line bg-fill-1 px-2.5 text-body text-fg hover:border-line-2 sm:w-[200px] sm:flex-none"
            >
              <option value="">Every class</option>
              {classes.map((c) => (
                <option key={c} value={c}>
                  {prettyClass(c)}
                </option>
              ))}
            </select>
          )}
          {info.images > 0 && (
            <label className="flex shrink-0 cursor-pointer items-center gap-2 text-secondary text-fg-2">
              <Switch checked={pictured} onCheckedChange={(v) => set('pictures', v ? '1' : '')} label="With a picture only" />
              Pictures
            </label>
          )}
        </div>
      </div>
      {isPending ? (
        <PageSkeleton />
      ) : error ? (
        <LoadFailed error={error} />
      ) : (
        <>
          <p className="py-3 text-caption text-fg-4" aria-live="polite">
            {list.length === data!.length ? `${list.length.toLocaleString('en')} ${info.title.toLowerCase()}` : `${list.length.toLocaleString('en')} of ${data!.length.toLocaleString('en')}`}
          </p>
          {list.length === 0 ? (
            <p className="py-10 text-center text-body text-fg-3">Nothing matches.</p>
          ) : (
            <VirtuosoGrid
              useWindowScroll
              data={list}
              increaseViewportBy={600}
              listClassName="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4"
              computeItemKey={(_, e) => e.name ?? e.hash}
              itemContent={(_, e) => (
                <Link to={`/docs/catalog/${info.kind}/${catalogSlug(e)}`} className="group flex h-full flex-col gap-2 rounded-lg border border-line p-2.5 transition-colors hover:border-line-2 hover:bg-fill-1">
                  <Thumb entry={e} kind={info.kind} className="aspect-[2/1] w-full" />
                  <span className="min-w-0 px-0.5">
                    <span className={cn('block truncate text-body text-fg group-hover:text-accent-fg', !e.display_name && 'font-mono text-[13px]')}>{title(e)}</span>
                    <span className="block truncate text-caption text-fg-3">{[e.display_name ? e.name : null, prettyClass(e.class)].filter(Boolean).join(' · ') || ' '}</span>
                    <code className="block truncate font-mono text-[11px] text-fg-4">{e.hash}</code>
                  </span>
                </Link>
              )}
            />
          )}
        </>
      )}
      <Credits />
    </div>
  );
}

/* /docs/catalog/:kind/:name */

function flatten(value: unknown, prefix = ''): [string, string][] {
  if (value && typeof value === 'object' && !Array.isArray(value)) {
    return Object.entries(value as Record<string, unknown>).flatMap(([k, v]) => flatten(v, prefix ? `${prefix} › ${k}` : k));
  }
  return [[prefix, Array.isArray(value) ? value.join(', ') : String(value)]];
}

const MAKERS: Record<string, string> = { vehicles: 'Vehicle', peds: 'Ped', objects: 'Object' };

function usage(kind: string, e: CatalogEntry): { code: string; note: ReactNode } | null {
  if (!e.name) return null;
  const maker = MAKERS[kind];
  if (maker) {
    return {
      code: `Command.Register('spawn', function(player)\n    if not player then return end\n    ${maker}.Create('${e.name}', player:GetPosition())\nend)`,
      note: (
        <>
          A shared one, every game shows it:{' '}
          <Link to={`/docs/reference/class/${maker}#function-Create`} className="font-mono text-accent-fg hover:underline">
            {maker}.Create
          </Link>
          . Natives that take a model take the name too.
        </>
      ),
    };
  }
  if (kind === 'weapon_specs') {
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
  if (kind === 'weapons') {
    return { code: `local hash = Hash.Of('${e.name}') -- ${e.hash}`, note: 'Weapon natives take this hash, or the name.' };
  }
  return null;
}

export function CatalogEntryPage() {
  const { kind = '', name = '' } = useParams();
  const info = manifest.catalog?.kinds.find((k) => k.kind === kind);
  const { data, error, isPending } = useDocFile<CatalogEntry[]>(info?.file ?? null);
  const entry = data?.find((e) => (e.name ?? e.hash) === name);
  useDocMeta(entry ? title(entry) : name, entry ? `${title(entry)} (${entry.name ?? entry.hash}), a GTA VI ${kind.replace(/s$/, '').replace('_', ' ')}: its model key and hashes for ROME VI scripts.` : '', `/docs/catalog/${kind}/${name}`);
  if (!info) return <DocsNotFound what="part of the catalog" />;
  if (isPending) return <PageSkeleton />;
  if (error) return <LoadFailed error={error} />;
  if (!entry) return <DocsNotFound what={info.title.toLowerCase().replace(/s$/, '')} />;
  const stats = entry.stats ? flatten(entry.stats) : [];
  const use = usage(kind, entry);
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }, { to: `/docs/catalog/${kind}`, label: info.title }, { label: title(entry) }]} />
      <PageTitle title={title(entry)} mono={!entry.display_name}>
        {entry.class && <Badge>{prettyClass(entry.class)}</Badge>}
        {!entry.name && <Badge tone="warn">Known by its key only</Badge>}
      </PageTitle>
      {entry.image && (
        <div className="mb-6 grid place-items-center rounded-lg border border-line bg-fill-1 p-4">
          <img src={entry.image} alt={title(entry)} className="max-h-[256px] w-auto max-w-full object-contain" />
        </div>
      )}
      <div className="flex flex-col items-start gap-2">
        {entry.name && <CopyValue value={entry.name} label="Name" />}
        <CopyValue value={entry.hash} label={MODEL_KINDS.has(kind) ? 'Model key' : 'Hash'} />
        {entry.joaat && <CopyValue value={entry.joaat} label="JOAAT" />}
      </div>
      <div className="mt-4">
        <HashNote kind={kind} />
      </div>
      {use && (
        <>
          <PartTitle>Use it</PartTitle>
          <CodeBox code={use.code} label="Lua" />
          <p className="mt-2 text-secondary text-fg-3">{use.note}</p>
        </>
      )}
      {stats.length > 0 && (
        <>
          <PartTitle>Data</PartTitle>
          <div className="doc-table">
            <table>
              <tbody>
                {stats.map(([k, v]) => (
                  <tr key={k}>
                    <td className="text-fg-3">{k}</td>
                    <td className="w-full font-mono text-[13px] break-all text-fg-2">{v}</td>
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

/* /docs/catalog/objects */

const OBJECT_RESULTS = 200;

async function loadObjectNames(chunks: number): Promise<string[]> {
  const parts = await Promise.all(Array.from({ length: chunks }, (_, i) => fetchDocFile<string[]>(`catalog/objects-names-${i}.json`)));
  return parts.flat();
}

async function lookupHash(hash: string): Promise<string | undefined> {
  const kind = hash.length === 18 ? 'key' : 'joaat';
  const file = `catalog/objects-${kind}-${hash.slice(2, 4)}.json`;
  if (!(file in manifest.files)) return undefined;
  const map = await fetchDocFile<Record<string, string>>(file);
  return map[hash];
}

export function ObjectsPage() {
  const objects = manifest.catalog?.objects;
  const [query, setQuery] = useState('');
  const deferred = useDeferredValue(query.trim());
  const isHash = /^0x([0-9a-f]{8}|[0-9a-f]{16})$/i.test(deferred);
  const hash = isHash ? `0x${deferred.slice(2).toUpperCase()}` : '';
  useDocMeta('Objects', `Search all ${objects?.count.toLocaleString('en') ?? ''} GTA VI object names, with their model keys and JOAAT hashes.`, '/docs/catalog/objects');
  // Every name, in chunks, once someone searches by name.
  const names = useQuery({ queryKey: ['catalog-objects'], queryFn: () => loadObjectNames(objects!.chunks), enabled: !!objects && deferred.length >= 2 && !isHash, staleTime: Infinity, gcTime: Infinity });
  const byHash = useQuery({ queryKey: ['catalog-object-hash', hash], queryFn: () => lookupHash(hash), enabled: !!objects && isHash, staleTime: Infinity });
  const results = useMemo(() => {
    if (isHash) return byHash.data ? [byHash.data] : [];
    if (!names.data || deferred.length < 2) return [];
    const q = deferred.toLowerCase();
    const out: string[] = [];
    for (const n of names.data) {
      if (n.includes(q)) {
        out.push(n);
        if (out.length > OBJECT_RESULTS) break;
      }
    }
    return out;
  }, [names.data, byHash.data, deferred, isHash]);

  if (!objects) {
    return (
      <div className={DOC_COLUMN}>
        <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }, { label: 'Objects' }]} />
        <ComingSoon />
      </div>
    );
  }
  const loading = (isHash ? byHash.isFetching : names.isFetching) && deferred.length >= 2;
  return (
    <div className={DOC_COLUMN}>
      <Crumbs items={[{ to: '/docs', label: 'Docs' }, { to: '/docs/catalog', label: 'Game catalog' }, { label: 'Objects' }]} />
      <PageTitle title="Objects" lead={<HashNote kind="objects" />} />
      <p className="-mt-4 mb-5 text-secondary text-fg-3">
        All {objects.count.toLocaleString('en')} named archetypes of the game: props, map pieces and their LODs, as the game lists them.
      </p>
      <div className="relative">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
        <Input type="search" autoFocus value={query} onChange={(e) => setQuery(e.target.value)} placeholder="A name (chair, barrier…) or a key (0x…)" aria-label="Search objects" className="pl-9" />
      </div>
      <p className="py-3 text-caption text-fg-4" aria-live="polite">
        {deferred.length < 2 && !isHash
          ? 'Type at least two letters. The names load on your first search (about 1 MB).'
          : loading
            ? 'Searching…'
            : results.length > OBJECT_RESULTS
              ? `The first ${OBJECT_RESULTS}: narrow the search for the rest.`
              : `${results.length} found`}
      </p>
      <ul className="divide-y divide-line rounded-lg border border-line empty:hidden">
        {results.slice(0, OBJECT_RESULTS).map((n) => (
          <ObjectRow key={n} name={n} />
        ))}
      </ul>
      <Credits />
    </div>
  );
}

function ObjectRow({ name }: { name: string }) {
  const key = useMemo(() => modelKey(name), [name]);
  const hash = useMemo(() => joaat(name), [name]);
  return (
    <li className="flex flex-col gap-1.5 px-3 py-2.5 sm:flex-row sm:items-center sm:gap-3">
      <code className="min-w-0 flex-1 truncate font-mono text-[13px] text-fg">{name}</code>
      <span className="flex flex-wrap gap-1.5">
        <CopyValue value={key} label="Key" />
        <CopyValue value={hash} label="JOAAT" />
      </span>
    </li>
  );
}
