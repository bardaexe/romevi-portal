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
  | { kind: 'hash'; note?: string }
  /** Lua with `{key}` for the entry: its name quoted, or its hash for one known by its key only. */
  | { kind: 'code'; code: string; note: string };

/** The headings the catalog's home page groups its kinds under, in this order. */
export const CATALOG_SECTIONS = [
  { id: 'game', title: 'Vehicles, weapons, peds and objects', lead: '' },
  { id: 'blips', title: 'Blips', lead: 'The icons, styles, modifiers and colours of the game’s map and radar blips.' },
  { id: 'markers', title: 'Markers', lead: 'The shapes and colours of the game’s markers in the world.' },
] as const;

export type CatalogSection = (typeof CATALOG_SECTIONS)[number]['id'];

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
  /**
   * `glyph`: small icons with alpha, shown on a dark tile and not smoothed; `swatch`: a colour,
   * the entry's `swatch` (RGBA hex) filling its tile.
   */
  picture: 'photo' | 'glyph' | 'swatch';
  /** Its entries are in the docs-wide search (Ctrl K) and the sitemap. */
  search: boolean;
  /** The home page's heading it is listed under. */
  section: CatalogSection;
  /** The natives that take its hash, named in its hash note. */
  takes?: string[];
  /** What it is, a few sentences under the title of its page. */
  about?: string;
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
  section: 'game',
};

/** A blip made in a player's game by an in-game function, for the blip kinds' examples. */
const blipAt = (body: string) => `local show = InGameFunction(function(x, y, z)
${body}
end)

Command.Register('blip', function(player)
    if not player then return end
    local at = player:GetPosition()
    show:Run(player, at.x, at.y, at.z)
end)`;

/** In the order of the catalog's home page. */
export const CATALOG_KIND_SPECS: CatalogKindSpec[] = [
  { ...DEFAULTS, kind: 'vehicles', title: 'Vehicles', singular: 'vehicle', note: 'model', use: { kind: 'create', class: 'Vehicle' }, search: true },
  { ...DEFAULTS, kind: 'weapons', title: 'Weapons', singular: 'weapon', note: 'weapon', use: { kind: 'hash', note: 'Weapon natives take this hash, or the name.' }, search: true },
  { ...DEFAULTS, kind: 'weapon_specs', title: 'Weapon specs', singular: 'weapon spec', note: 'weapon', use: { kind: 'give-weapon' }, search: true },
  { ...DEFAULTS, kind: 'peds', title: 'Peds', singular: 'ped', note: 'model', use: { kind: 'create', class: 'Ped' }, search: true },
  { ...DEFAULTS, kind: 'clothing', title: 'Clothing', singular: 'garment', rows: 'names', pageSize: CATALOG_NAMES_PAGE },
  { ...DEFAULTS, kind: 'objects', title: 'Objects', singular: 'object', rows: 'names', pageSize: CATALOG_NAMES_PAGE, note: 'model', use: { kind: 'create', class: 'Object' } },
  {
    ...DEFAULTS,
    kind: 'blip_icons',
    title: 'Blip icons',
    singular: 'blip icon',
    picture: 'glyph',
    section: 'blips',
    takes: ['SET_BLIP_SPRITE'],
    about: 'The pictures a blip shows on the map and the radar (its sprite), each the game’s own texture. A blip gets one from its style, and SET_BLIP_SPRITE puts another on top. Icons known by their key only are in the game’s icon table with no name; a few textures are not in the table at all, and their pages say so.',
    use: {
      kind: 'code',
      code: blipAt("    local blip = Native.Map.BLIP_ADD_FOR_COORDS('default', Vector3(x, y, z))\n    Native.Hud.SET_BLIP_SPRITE(blip, {key}, true)"),
      note: 'Puts a blip with this icon at the player, on their map only: the plain style `default`, then the icon (true: the blip also takes its name from the icon’s label). The blip stays on that player’s map until a script removes it.',
    },
  },
  {
    ...DEFAULTS,
    kind: 'blip_styles',
    title: 'Blip styles',
    singular: 'blip style',
    picture: 'glyph',
    section: 'blips',
    takes: ['BLIP_ADD_FOR_COORDS', 'BLIP_ADD_FOR_ENTITY', 'BLIP_ADD_FOR_RADIUS', '_BLIP_ADD_FOR_STYLE', '_BLIP_SET_STYLE'],
    about: 'What a blip is made with: its icon, its colour and how it behaves. A style built on another (its parent) takes from it what it does not set itself; the page says where each part comes from. The game keeps styles and modifiers in one table, so a key with no known name may be either.',
    use: {
      kind: 'code',
      code: blipAt('    Native.Map.BLIP_ADD_FOR_COORDS({key}, Vector3(x, y, z))'),
      note: 'Puts a blip of this style at the player, on their map only. The blip stays on that player’s map until a script removes it.',
    },
  },
  {
    ...DEFAULTS,
    kind: 'blip_modifiers',
    title: 'Blip modifiers',
    singular: 'blip modifier',
    picture: 'glyph',
    section: 'blips',
    takes: ['BLIP_ADD_MODIFIER', 'BLIP_REMOVE_MODIFIER'],
    about: 'What changes a blip that exists: hide it, flash it, pulse it, half its alpha, fade it out, add an overlay or a colour. BLIP_ADD_MODIFIER puts one on and BLIP_REMOVE_MODIFIER takes it off, as the game’s own scripts do. Each page shows the colour and overlay a modifier carries; what the others do is known from their names.',
    use: {
      kind: 'code',
      code: blipAt("    local blip = Native.Map.BLIP_ADD_FOR_COORDS('default', Vector3(x, y, z))\n    Native.Map.BLIP_ADD_MODIFIER(blip, {key})"),
      note: 'Puts a blip at the player, on their map only, and this modifier on it; BLIP_REMOVE_MODIFIER with the same key takes it off.',
    },
  },
  {
    ...DEFAULTS,
    kind: 'blip_colors',
    title: 'Blip colours',
    singular: 'colour',
    picture: 'swatch',
    section: 'blips',
    about: 'The game’s named colours, each with its RGBA, from its colour table. Blip styles and modifiers name their colour by one of these keys, and so do markers; a blip takes a colour from its style or a modifier. The game keeps three more colours beside each (assumed: for its colour-blind settings).',
    use: { kind: 'hash', note: 'Styles, modifiers and markers carry this key; a script gives a blip a colour through a style or a modifier that has it.' },
  },
  {
    ...DEFAULTS,
    kind: 'marker_types',
    title: 'Marker types',
    singular: 'marker type',
    section: 'markers',
    about: 'The game’s three marker shapes, each drawn with a model of its own. The game makes a marker with _CREATE_MARKER from a structure (the type’s key, a position, a colour key, a rotation in radians, a scale), which a script cannot build. The names are proven by their hashes, and the game’s marker table links each type to its model.',
    use: null,
  },
  {
    ...DEFAULTS,
    kind: 'marker_colors',
    title: 'Marker colours',
    singular: 'marker colour',
    picture: 'swatch',
    section: 'markers',
    about: 'The colours the game’s own scripts give markers. A marker’s colour is a key of the same colour table as the blip colours.',
    use: { kind: 'hash', note: 'The marker structure carries this key as its colour.' },
  },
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
