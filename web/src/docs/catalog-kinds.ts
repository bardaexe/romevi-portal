/*
 * The game catalog's kinds, shared by the build (web/docs-build) and the pages.
 *
 * A kind is a list in catalog.json (`vehicles`, `peds`…) or a names file next to it
 * (`objects.txt`). Its entry here says how it is shown; a list with no entry here is shown
 * with `DEFAULTS`, so a new kind needs only its data, and an entry here only to change how it
 * looks. A kind listed here but absent from the data is left out of the site.
 */

/** Which hash note a kind's pages carry. */
export type CatalogHashNote =
  /** The 64-bit model key (and the 32-bit JOAAT beside it): vehicles, peds, objects. */
  | 'model'
  /** The 32-bit JOAAT weapon natives take. */
  | 'weapon'
  /** The 32-bit JOAAT, nothing more said. */
  | 'hash';

/** What the entry page's "Use it" box shows. */
export type CatalogUse =
  /** `<Class>.Create('<name>', …)` in a command. */
  | { kind: 'create'; class: string }
  /** `player:GiveWeapon('<name>')`. */
  | { kind: 'give-weapon' }
  /** `Hash.Of('<name>')`. */
  | { kind: 'hash'; note?: string };

export interface CatalogKindSpec {
  /** Its list's key in catalog.json, and its address: `/docs/catalog/<kind>`. */
  kind: string;
  /** Plural, as a heading: Weapon specs. */
  title: string;
  /** One of them, in words: weapon spec. */
  singular: string;
  /**
   * `cards`: a grid of pictures; `names`: rows of names (objects: their names alone; a kind of
   * full entries, such as clothing, links each row to its entry's page).
   */
  rows: 'cards' | 'names';
  /** Entries per page: 60 cards (2, 3 and 4 columns), 100 names. */
  pageSize: number;
  note: CatalogHashNote;
  use: CatalogUse | null;
  /** `glyph`: small white icons with alpha, shown on a dark tile and not smoothed. */
  picture: 'photo' | 'glyph';
  /** Its entries are in the docs-wide search (Ctrl K) and the sitemap. */
  search: boolean;
}

export const CATALOG_CARDS_PAGE = 60;
export const CATALOG_NAMES_PAGE = 100;

const DEFAULTS: Omit<CatalogKindSpec, 'kind' | 'title' | 'singular'> = {
  rows: 'cards',
  pageSize: CATALOG_CARDS_PAGE,
  note: 'hash',
  use: { kind: 'hash' },
  picture: 'photo',
  search: false,
};

/** In the order of the catalog's home page. */
export const CATALOG_KIND_SPECS: CatalogKindSpec[] = [
  { ...DEFAULTS, kind: 'vehicles', title: 'Vehicles', singular: 'vehicle', note: 'model', use: { kind: 'create', class: 'Vehicle' }, search: true },
  { ...DEFAULTS, kind: 'weapons', title: 'Weapons', singular: 'weapon', note: 'weapon', use: { kind: 'hash', note: 'Weapon natives take this hash, or the name.' }, search: true },
  { ...DEFAULTS, kind: 'weapon_specs', title: 'Weapon specs', singular: 'weapon spec', note: 'weapon', use: { kind: 'give-weapon' }, search: true },
  { ...DEFAULTS, kind: 'peds', title: 'Peds', singular: 'ped', note: 'model', use: { kind: 'create', class: 'Ped' }, search: true },
  { ...DEFAULTS, kind: 'clothing', title: 'Clothing', singular: 'garment', rows: 'names', pageSize: CATALOG_NAMES_PAGE },
  { ...DEFAULTS, kind: 'blips', title: 'Blips', singular: 'blip', picture: 'glyph' },
  { ...DEFAULTS, kind: 'objects', title: 'Objects', singular: 'object', rows: 'names', pageSize: CATALOG_NAMES_PAGE, note: 'model', use: { kind: 'create', class: 'Object' } },
];

/** `weapon_specs` → Weapon specs. */
function words(kind: string) {
  const s = kind.replace(/_/g, ' ');
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** A kind's spec: its entry above, or the defaults for a kind the data has and this file not. */
export function catalogKindSpec(kind: string): CatalogKindSpec {
  const known = CATALOG_KIND_SPECS.find((k) => k.kind === kind);
  if (known) return known;
  const title = words(kind);
  return { ...DEFAULTS, kind, title, singular: title.toLowerCase().replace(/s$/, '') };
}

/** Kinds of fewer entries keep their full entries in one file; larger ones shard them. */
export const CATALOG_ONE_FILE = 500;

/**
 * The pages to load ahead once page `current` of `pages` is shown: the next three, the first
 * and the last, inside the range, without the current one or repeats.
 */
export function preloadPages(current: number, pages: number): number[] {
  const out: number[] = [];
  for (const n of [current + 1, current + 2, current + 3, 1, pages]) {
    if (n >= 1 && n <= pages && n !== current && !out.includes(n)) out.push(n);
  }
  return out;
}

/** The address part of an entry's shard: `all`, or the first two hex digits of its slug's JOAAT. */
export function catalogShard(count: number, joaatOfSlug: string) {
  return count < CATALOG_ONE_FILE ? 'all' : joaatOfSlug.slice(2, 4).toLowerCase();
}
