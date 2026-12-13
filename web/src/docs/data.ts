import { useQuery } from '@tanstack/react-query';
import manifest from 'virtual:docs';
import type { DocsManifest, GuideRef, NativesIndex, RefEntry } from './types';
import { NATIVE_DOCUMENTED, NATIVE_EXAMPLES, NATIVE_REFUSED } from './types';
import { pascalOf } from './names';

export { catalogSlug, encodeName, refUrl } from './names';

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

/* The reference (natives aside): one file, kept once loaded. */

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
  namespace: string;
  hash: string;
  confidence: string;
  documented: boolean;
  refused: boolean;
  examples: boolean;
  pascal: string;
  aliases: string;
  /** Lower case name, spelling and aliases, for matching. */
  key: string;
}

export interface Natives {
  rows: NativeRow[];
  byName: Map<string, NativeRow>;
  byHash: Map<string, NativeRow>;
  namespaces: { name: string; count: number }[];
}

export function unpackNatives(index: NativesIndex): Natives {
  const rows = index.rows.map(([name, ns, hash, conf, flags, pascal, aliases]): NativeRow => {
    const spelled = pascal || pascalOf(name);
    return {
      name,
      namespace: index.namespaces[ns]!,
      hash: `0x${hash}`,
      confidence: index.confidences[conf]!,
      documented: (flags & NATIVE_DOCUMENTED) !== 0,
      refused: (flags & NATIVE_REFUSED) !== 0,
      examples: (flags & NATIVE_EXAMPLES) !== 0,
      pascal: spelled,
      aliases,
      key: `${name} ${spelled} ${aliases}`.toLowerCase(),
    };
  });
  const counts = new Map<string, number>();
  for (const r of rows) counts.set(r.namespace, (counts.get(r.namespace) ?? 0) + 1);
  return {
    rows,
    byName: new Map(rows.flatMap((r) => [[r.name.toUpperCase(), r] as const, [r.pascal.toUpperCase(), r] as const, ...r.aliases.split(' ').filter(Boolean).map((a) => [a.toUpperCase(), r] as const)])),
    byHash: new Map(rows.map((r) => [r.hash.toUpperCase(), r])),
    namespaces: [...counts].map(([name, count]) => ({ name, count })).sort((a, b) => a.name.localeCompare(b.name)),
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

/** Finds a native by name, FiveM spelling, alias or hash (`0x…`, any case). */
export function findNative(natives: Natives, query: string): NativeRow | undefined {
  const q = query.trim().toUpperCase();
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
