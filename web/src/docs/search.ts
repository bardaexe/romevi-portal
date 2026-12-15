/*
 * Search across the guides, the reference, the natives and the catalog, in the browser: the
 * build makes search.json (guides by part, classes and their members, the other reference
 * entries, catalog entries), and the natives come from their own index. Ranking: the whole
 * query as the title, then as a member's own name, then as the title's start, then inside it,
 * then every word somewhere (title words count most). A dot and a colon are the same to search,
 * so `Player.GetHealth` finds `Player:GetHealth`.
 */
import { CATALOG_KIND_SPECS } from './catalog-kinds';
import type { SearchDoc } from './types';
import type { NativeRow } from './data';
import { nativeName } from './names';

export interface SearchResult {
  title: string;
  url: string;
  kind: string;
  detail: string;
  score: number;
}

/** Splits on spaces; `_`, `.`, `:` stay part of a word, so `GET_ENTITY` and `Player:GetHealth` match. */
export function words(query: string) {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

/** Catalog entries are many and alike: they rank below the docs unless they match exactly. */
const CATALOG = new Set(CATALOG_KIND_SPECS.map((k) => k.singular));

const KIND_WEIGHT: Record<string, number> = {
  guide: 40,
  section: 12,
  class: 34,
  function: 30,
  method: 30,
  hook: 30,
  property: 28,
  page: 22,
  global: 22,
  command: 26,
  setting: 24,
  manifest: 20,
  shape: 18,
  event: 14,
  convar: 14,
  reason: 12,
  ace: 10,
  principal: 10,
  native: 8,
  vehicle: 6,
  weapon: 6,
  'weapon spec': 4,
  ped: 4,
};

/** A colon written as a dot: members are found either way. */
const same = (s: string) => s.toLowerCase().replace(/:/g, '.');

function scoreText(q: string, tokens: string[], doc: SearchDoc): number {
  const t = same(doc.t);
  if (t === q) return 1000;
  if (doc.n && doc.n.toLowerCase() === q) return 900;
  if (t.startsWith(q)) return 700 - Math.min(t.length, 200);
  if (t.includes(q)) return 500 - Math.min(t.length, 200);
  let score = 0;
  const d = doc.s.toLowerCase();
  const x = doc.x.toLowerCase();
  for (const w of tokens) {
    if (t.includes(w)) score += 60;
    else if (d.includes(w)) score += 20;
    else if (x.includes(w)) score += 8;
    else return 0;
  }
  return score;
}

export interface SearchOptions {
  audience?: string;
  limit?: number;
}

export function search(query: string, docs: SearchDoc[], natives: NativeRow[] | undefined, options: SearchOptions = {}): SearchResult[] {
  const q = same(query.trim());
  if (!q) return [];
  const tokens = words(q);
  const results: SearchResult[] = [];
  for (const doc of docs) {
    if (options.audience && doc.a && doc.a !== 'all' && doc.a !== options.audience) continue;
    let score = scoreText(q, tokens, doc);
    if (CATALOG.has(doc.k) && score < 1000) score *= 0.55;
    if (score > 0) results.push({ title: doc.t, url: doc.u, kind: doc.k, detail: doc.s, score: score + (KIND_WEIGHT[doc.k] ?? 0) });
  }
  if (natives) {
    const hash = /^0x[0-9a-f]{1,16}$/.test(q) ? `0x${q.slice(2).padStart(16, '0')}` : null;
    // A call as a script writes it (`Native.Entity.GET_ENTITY_HEALTH`) searches by its name.
    const nq = nativeName(q).toLowerCase();
    const nTokens = words(nq);
    // "entity health" finds GET_ENTITY_HEALTH: underscores count as spaces between words.
    const loose = nTokens.map((w) => w.replace(/_/g, ''));
    for (const n of natives) {
      let score = 0;
      if (!nq) break;
      if (hash) score = n.hash.toLowerCase() === hash ? 1000 : 0;
      else {
        const name = n.name.toLowerCase();
        if (name === nq) score = 1000;
        else if (name.startsWith(nq)) score = 650 - name.length;
        else if (n.key.includes(nq)) score = 450 - name.length;
        else if (loose.every((w) => n.key.includes(w) || name.replace(/_/g, '').includes(w))) score = 40 * nTokens.length - name.length / 10;
      }
      if (score > 0) {
        results.push({
          title: n.name,
          url: `/docs/natives/${n.name}`,
          kind: 'native',
          detail: `Native.${n.domain} · ${n.hash}`,
          score: score + KIND_WEIGHT.native! + (n.documented ? 6 : 0) - (n.refused ? 20 : 0),
        });
      }
    }
  }
  results.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title));
  return results.slice(0, options.limit ?? 50);
}
