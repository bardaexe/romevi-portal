/*
 * Search across the guides, the reference, the natives and the catalog, in the browser: the
 * build makes search.json (guides by part, reference entries, catalog entries), and the natives
 * come from their own index. Ranking: the whole query as the title, then as its start, then
 * inside it, then every word somewhere (title words count most).
 */
import type { SearchDoc } from './types';
import type { NativeRow } from './data';

export interface SearchResult {
  title: string;
  url: string;
  kind: string;
  detail: string;
  score: number;
}

/** Splits on spaces; `_`, `.`, `:` stay part of a word, so `GET_ENTITY` and `Citizen.Wait` match. */
export function words(query: string) {
  return query.toLowerCase().split(/\s+/).filter(Boolean);
}

/** Catalog entries are many and alike: they rank below the docs unless they match exactly. */
const CATALOG = new Set(['vehicle', 'weapon', 'weapon spec', 'ped']);

const KIND_WEIGHT: Record<string, number> = {
  guide: 40,
  section: 12,
  function: 30,
  event: 26,
  command: 26,
  setting: 24,
  manifest: 20,
  class: 20,
  ingame: 24,
  legacy: 10,
  convar: 14,
  ace: 10,
  principal: 10,
  native: 8,
  vehicle: 6,
  weapon: 6,
  'weapon spec': 4,
  ped: 4,
};

function scoreText(q: string, tokens: string[], title: string, detail: string, text: string): number {
  const t = title.toLowerCase();
  if (t === q) return 1000;
  if (t.startsWith(q)) return 700 - Math.min(t.length, 200);
  if (t.includes(q)) return 500 - Math.min(t.length, 200);
  let score = 0;
  const d = detail.toLowerCase();
  const x = text.toLowerCase();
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
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const tokens = words(q);
  const results: SearchResult[] = [];
  for (const doc of docs) {
    if (options.audience && doc.a && doc.a !== 'all' && doc.a !== options.audience) continue;
    let score = scoreText(q, tokens, doc.t, doc.s, doc.x);
    if (CATALOG.has(doc.k) && score < 1000) score *= 0.55;
    if (score > 0) results.push({ title: doc.t, url: doc.u, kind: doc.k, detail: doc.s, score: score + (KIND_WEIGHT[doc.k] ?? 0) });
  }
  if (natives) {
    const hash = /^0x[0-9a-f]{1,16}$/.test(q) ? `0x${q.slice(2).padStart(16, '0')}` : null;
    // "entity health" finds GET_ENTITY_HEALTH: underscores count as spaces between words.
    const loose = tokens.map((w) => w.replace(/_/g, ''));
    for (const n of natives) {
      let score = 0;
      if (hash) score = n.hash.toLowerCase() === hash ? 1000 : 0;
      else {
        const name = n.name.toLowerCase();
        const pascal = n.pascal.toLowerCase();
        if (name === q || pascal === q) score = 1000;
        else if (name.startsWith(q) || pascal.startsWith(q)) score = 650 - name.length;
        else if (n.key.includes(q)) score = 450 - name.length;
        else if (loose.every((w) => n.key.includes(w) || name.replace(/_/g, '').includes(w))) score = 40 * tokens.length - name.length / 10;
      }
      if (score > 0) {
        results.push({
          title: n.name,
          url: `/docs/natives/${n.name}`,
          kind: 'native',
          detail: `${n.namespace} · ${n.hash}`,
          score: score + KIND_WEIGHT.native! + (n.documented ? 6 : 0) - (n.refused ? 20 : 0),
        });
      }
    }
  }
  results.sort((a, b) => b.score - a.score || a.title.localeCompare(b.title));
  return results.slice(0, options.limit ?? 50);
}
