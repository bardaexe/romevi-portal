/*
 * The documentation data, as web/docs-build makes it from web/content (scripts/sync-docs.py
 * copies that from romevi-server). The small part (the sidebar, the data files' addresses) is
 * in the bundle as `virtual:docs`; the rest is JSON fetched when a page needs it.
 */

export type Audience = 'owners' | 'developers' | 'players' | 'all';

/** A guide in the sidebar. */
export interface GuideRef {
  /** `owners/install`; `owners` for owners/index.md; `` for the home page. */
  path: string;
  url: string;
  title: string;
  description: string;
  audience: Audience;
  section: string;
  /** The data file with its HTML (a key of `DocsManifest.files`). */
  file: string;
}

export interface NavSection {
  title: string;
  pages: GuideRef[];
}

export interface NavAudience {
  id: Exclude<Audience, 'all'>;
  title: string;
  sections: NavSection[];
}

export interface Heading {
  id: string;
  text: string;
  level: 2 | 3;
}

/** A guide's data file. */
export interface GuideData {
  html: string;
  headings: Heading[];
}

export interface ReferenceKindInfo {
  kind: string;
  /** Plural, for the index: Functions. */
  title: string;
  description: string;
  count: number;
}

export interface CatalogKindInfo {
  /** vehicles, weapons, weapon_specs, peds; objects has its own entry. */
  kind: string;
  title: string;
  count: number;
  file: string;
  /** How many have a picture. */
  images: number;
}

export interface CatalogInfo {
  gameBuild: string;
  kinds: CatalogKindInfo[];
  /** Every object's name, in `chunks` files (catalog/objects-names-<i>.json); keys are looked up in catalog/objects-key-<XX>.json and catalog/objects-joaat-<XX>.json by their first two hex digits. */
  objects: { count: number; chunks: number } | null;
}

export interface DocsManifest {
  home: GuideRef;
  audiences: NavAudience[];
  /** Pages of the portal's own (Use with AI). */
  extra: GuideRef[];
  referenceKinds: ReferenceKindInfo[];
  natives: { count: number; callable: number; documented: number; gameBuild: string; rule: string };
  /** Null until a catalog has been synced. */
  catalog: CatalogInfo | null;
  source: { commit: string | null; date: string | null };
  /** Data file name → its address (hashed, cached for good). */
  files: Record<string, string>;
}

/** Markdown fields of the reference arrive as HTML. */
export interface Param {
  name: string;
  type: string;
  optional?: boolean;
  variadic?: boolean;
  doc: string;
  choices?: string[];
}

export interface Example {
  title: string;
  /** Highlighted HTML of the Lua, with its copy button. */
  html: string;
}

/** One entry of the reference (natives aside), its fields as in romevi-api.json. */
export interface RefEntry {
  id: string;
  kind: string;
  name: string;
  /** Inline HTML. */
  summary: string;
  /** Block HTML, may be empty. */
  description: string;
  /** Where it applies: sides of a function, contexts of a command, audience of an event. */
  sides: string[];
  /** active, ignored, refused, read, ignored-with-note; absent when it has none. */
  status?: string;
  /** A group for the kind's index (topic, console group, audience). */
  group: string;
  signature?: string;
  params: Param[];
  returns: { type: string; name?: string; doc: string }[];
  fields: Param[];
  overloads: string[];
  examples: Example[];
  /** Label → value rows: default, usage, takes, range, ace… (value HTML). */
  facts: [string, string][];
  see: string[];
  methods: string[];
  definedIn?: string;
  since?: string | null;
}

/** The natives' compact index: columns, one row per native. */
export interface NativesIndex {
  namespaces: string[];
  confidences: string[];
  /** [name, namespace index, hash without 0x, confidence index, flags, pascal name or "" when it is the usual spelling, aliases joined by space] */
  rows: [string, number, string, number, number, string, string][];
}

/** Flags of a native row. */
export const NATIVE_DOCUMENTED = 1;
export const NATIVE_REFUSED = 2;
export const NATIVE_EXAMPLES = 4;

export interface Native {
  name: string;
  namespace: string;
  hash: string;
  params: { name: string; type: string }[];
  returns: string;
  confidence: string;
  aliases: string[];
  pascal: string | null;
  refused: string | null;
  documented: boolean;
  examples: Example[];
}

/** A searchable thing that is not a native (those come from the natives index). */
export interface SearchDoc {
  /** Title. */
  t: string;
  /** Address. */
  u: string;
  /** guide · section · function · event · … */
  k: string;
  /** Where: the guide's title for a section, the summary for an entry. */
  s: string;
  /** Text to match (plain). */
  x: string;
  /** Audience of a guide. */
  a?: string;
}

export interface CatalogEntry {
  /** Null for the few peds known only by their key. */
  name: string | null;
  /** Models: the 64-bit model key. Weapons: the 32-bit JOAAT. */
  hash: string;
  /** Models: the 32-bit JOAAT name hash. */
  joaat?: string;
  display_name?: string;
  display_name_source?: string;
  class?: string;
  stats?: Record<string, unknown>;
  image?: string;
  image_via?: string;
}
