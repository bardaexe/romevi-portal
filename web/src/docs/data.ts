import { useQuery } from '@tanstack/react-query';
import manifest from 'virtual:docs';
import { api } from '@/lib/api';
import type { CatalogEntry, CatalogKindInfo, CatalogPage, CatalogPageFile, ClassInfo, DocsManifest, GuideRef, NativesIndex, RefEntry } from './types';
import { NATIVE_DOCUMENTED, NATIVE_EXAMPLES, NATIVE_REFUSED } from './types';
import { catalogShard } from './catalog-kinds';
import { joaat } from './hashes';
import { nativeName } from './names';

export { catalogSlug, encodeName, refLabel, refUrl } from './names';

export { manifest };

/** Fetches one of the docs' data files (hashed, so it never changes under its address). */
export async function fetchDocFile<T>(name: string): Promise<T> {
  const address = (manifest as DocsManifest).files[name];
  if (!address) throw new Error(`No docs data named ${name}`);
  const response = await fetch(address);
  if (!response.ok) throw new Error(`Loading ${name} failed (${response.status})`);
  return (await response.json()) as T;
}

export function useDocFile<T>(name: string | null) {
  return useQuery({
    queryKey: ['docs-file', name],
    queryFn: () => fetchDocFile<T>(name!),
    enabled: !!name && name in manifest.files,
    staleTime: Infinity,
    gcTime: 30 * 60_000,
    retry: 1,
  });
}

/** Every guide, in sidebar order (the home page first, the portal's own last). */
export const allGuides: GuideRef[] = [
  manifest.home,
  ...manifest.audiences.flatMap((a) => a.sections.flatMap((s) => s.pages)),
  ...manifest.extra,
];

export function guideByPath(path: string): GuideRef | undefined {
  const clean = path.replace(/^\/+|\/+$/g, '');
  return allGuides.find((g) => g.path === clean);
}

/** The guides before and after one, within its audience. */
export function neighbours(guide: GuideRef): { prev?: GuideRef; next?: GuideRef } {
  const audience = manifest.audiences.find((a) => a.sections.some((s) => s.pages.some((p) => p.url === guide.url)));
  const list = audience ? audience.sections.flatMap((s) => s.pages) : [];
  const at = list.findIndex((p) => p.url === guide.url);
  if (at < 0) return {};
  return { prev: list[at - 1], next: list[at + 1] };
}

/** A class or group by name, as the manifest lists them. */
export function classByName(name: string): ClassInfo | undefined {
  return manifest.classes.find((c) => c.name === name);
}

/* The reference (classes and natives aside): one file, kept once loaded. */

export interface Reference {
  entries: RefEntry[];
  byId: Map<string, RefEntry>;
}

let referencePromise: Promise<Reference> | undefined;
export function loadReference(): Promise<Reference> {
  referencePromise ??= fetchDocFile<RefEntry[]>('reference.json').then((entries) => ({
    entries,
    byId: new Map(entries.map((e) => [e.id, e])),
  }));
  return referencePromise;
}

export function useReference() {
  return useQuery({ queryKey: ['docs-reference'], queryFn: loadReference, staleTime: Infinity, gcTime: Infinity });
}

/* The natives' index, unpacked once. */

export interface NativeRow {
  name: string;
  /** The domain scripts call it in: `Native.Entity.…`. */
  domain: string;
  hash: string;
  confidence: string;
  documented: boolean;
  refused: boolean;
  examples: boolean;
  /** Older names, joined by spaces: found by search, never called. */
  aliases: string;
  /** Lower case name and aliases, for matching. */
  key: string;
}

export interface Natives {
  rows: NativeRow[];
  byName: Map<string, NativeRow>;
  byHash: Map<string, NativeRow>;
  domains: { name: string; count: number }[];
}

export function unpackNatives(index: NativesIndex): Natives {
  const rows = index.rows.map(([name, domain, hash, conf, flags, aliases]): NativeRow => ({
    name,
    domain: index.domains[domain]!,
    hash: `0x${hash}`,
    confidence: index.confidences[conf]!,
    documented: (flags & NATIVE_DOCUMENTED) !== 0,
    refused: (flags & NATIVE_REFUSED) !== 0,
    examples: (flags & NATIVE_EXAMPLES) !== 0,
    aliases,
    key: `${name} ${aliases}`.toLowerCase(),
  }));
  const counts = new Map<string, number>();
  for (const r of rows) counts.set(r.domain, (counts.get(r.domain) ?? 0) + 1);
  return {
    rows,
    byName: new Map(rows.flatMap((r) => [[r.name.toUpperCase(), r] as const, ...r.aliases.split(' ').filter(Boolean).map((a) => [a.toUpperCase(), r] as const)])),
    byHash: new Map(rows.map((r) => [r.hash.toUpperCase(), r])),
    domains: [...counts].map(([name, count]) => ({ name, count })).sort((a, b) => a.name.localeCompare(b.name)),
  };
}

let nativesPromise: Promise<Natives> | undefined;
export function loadNatives(): Promise<Natives> {
  nativesPromise ??= fetchDocFile<NativesIndex>('natives-index.json').then(unpackNatives);
  return nativesPromise;
}

export function useNatives() {
  return useQuery({ queryKey: ['docs-natives'], queryFn: loadNatives, staleTime: Infinity, gcTime: Infinity });
}

/**
 * Finds a native by name, older name or hash (`0x…`), in any case. A call as a script writes it
 * finds it too: `Native.Entity.GET_ENTITY_HEALTH`, `player.Native.Await.Entity.GET_ENTITY_HEALTH`.
 */
export function findNative(natives: Natives, query: string): NativeRow | undefined {
  const q = nativeName(query).toUpperCase();
  if (/^0X[0-9A-F]{1,16}$/.test(q)) return natives.byHash.get(`0x${q.slice(2).padStart(16, '0')}`);
  return natives.byName.get(q);
}

/** How sure the native's name is, as a tone and a word. */
export function confidenceTone(confidence: string): { tone: 'ok' | 'accent' | 'neutral' | 'danger'; label: string } {
  if (['traced', 'corroborated', 'verified-high', 'verified-medium'].includes(confidence)) return { tone: 'ok', label: 'Confirmed' };
  if (['unnamed', 'verified-deny'].includes(confidence)) return { tone: 'danger', label: 'Unnamed' };
  if (['vise:proposed', 'guide-order-conflict'].includes(confidence)) return { tone: 'neutral', label: 'Proposed' };
  return { tone: 'accent', label: 'Likely' };
}

/* The game catalog: a group of files per kind, and the API's search over everything. */

export function catalogKind(kind: string): CatalogKindInfo | undefined {
  return manifest.catalog?.kinds.find((k) => k.kind === kind);
}

/** The address of a file of a kind's group: `p/3.json`, `e/all.json`. */
export function catalogFileUrl(info: CatalogKindInfo, path: string) {
  const base = (manifest as DocsManifest).groups[info.group];
  if (!base) throw new Error(`No catalog data for ${info.kind}`);
  return `${base}/${path}`;
}

export function catalogPageUrl(info: CatalogKindInfo, n: number) {
  return catalogFileUrl(info, `p/${n}.json`);
}

async function fetchCatalogFile<T>(info: CatalogKindInfo, path: string, signal?: AbortSignal): Promise<T> {
  const response = await fetch(catalogFileUrl(info, path), { signal });
  if (!response.ok) throw new Error(`Loading ${info.title.toLowerCase()} failed (${response.status})`);
  return (await response.json()) as T;
}

/** Page `n` of a kind, unfiltered: a static file. */
export async function fetchCatalogPage(info: CatalogKindInfo, n: number, signal?: AbortSignal): Promise<CatalogPage> {
  const file = await fetchCatalogFile<CatalogPageFile>(info, `p/${n}.json`, signal);
  return { items: file.items, total: info.count, page: n, pages: info.pages };
}

/** An entry in full, by its slug (its name, or its key when it has none), from its shard. */
export async function fetchCatalogEntry(info: CatalogKindInfo, slug: string): Promise<CatalogEntry | null> {
  if (info.entries === 'none') return null;
  const list = await fetchCatalogFile<CatalogEntry[]>(info, `e/${catalogShard(info.count, joaat(slug))}.json`);
  return list.find((e) => (e.name ?? e.hash) === slug) ?? null;
}

/** What narrows a list: a query and the filters; empty strings when unset. */
export interface CatalogFilters {
  q: string;
  class: string;
  character: string;
  pictures: boolean;
}

export function isFiltered(f: CatalogFilters) {
  return !!(f.q.trim() || f.class || f.character || f.pictures);
}

/** The search API's address for a page of a filtered list. */
export function catalogSearchPath(info: CatalogKindInfo, f: CatalogFilters, page: number) {
  const params = new URLSearchParams();
  if (f.q.trim()) params.set('q', f.q.trim());
  if (f.class) params.set('class', f.class);
  if (f.character) params.set('character', f.character);
  if (f.pictures) params.set('pictures', '1');
  params.set('page', String(page));
  params.set('size', String(info.pageSize));
  return `/catalog/${encodeURIComponent(info.kind)}?${params}`;
}

/** Page `page` of a filtered list, searched by the API over the whole kind. */
export function searchCatalog(info: CatalogKindInfo, f: CatalogFilters, page: number, signal?: AbortSignal): Promise<CatalogPage> {
  return api.get<CatalogPage>(catalogSearchPath(info, f, page), signal);
}

/**
 * A kind of names alone (objects): an exact key's lookup (`0x` and 8 or 16 hex digits), from its
 * static lookup files: the name, or null. Undefined when the query is not a key or the kind has
 * no lookups (a kind of full entries, whose search the API does).
 */
export async function lookupCatalogKey(info: CatalogKindInfo, query: string, signal?: AbortSignal): Promise<string | null | undefined> {
  const m = /^0x([0-9a-f]{8}|[0-9a-f]{16})$/i.exec(query.trim());
  if (!m || info.entries !== 'none') return undefined;
  const hex = m[1]!.toUpperCase();
  const path = `${hex.length === 16 ? 'k' : 'j'}/${hex.slice(0, 2).toLowerCase()}.json`;
  const response = await fetch(catalogFileUrl(info, path), { signal });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`Loading ${info.title.toLowerCase()} failed (${response.status})`);
  const map = (await response.json()) as Record<string, string>;
  return map[`0x${hex}`] ?? null;
}
