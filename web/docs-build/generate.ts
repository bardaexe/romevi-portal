/*
 * Makes the docs site's data from web/content (copied from romevi-server by
 * scripts/sync-docs.py) and web/docs-pages (the portal's own pages):
 *
 *   guide/<path>.json       a guide's HTML and headings
 *   class/<Name>.json       a class's or group's page: every member, its tables, what it inherits
 *   reference.json          every other reference entry but the natives, Markdown already HTML
 *   natives-index.json      every native in a few columns: what the list and search need
 *   natives/<Domain>.json   one domain's natives in full
 *   search.json             guides by part, classes, members and entries, for the search box
 *
 * and, when a game catalog is synced, a group of files per kind (catalog-<kind>/: its pages,
 * its entries in shards, a names kind's key lookups; see `CatalogKindInfo`), plus the manifest
 * (the sidebar, the classes, the files' and groups' names) that goes into the bundle.
 * The reference is romevi-api.json of schema version 2: the API is classes and groups, each
 * with its functions, methods, properties and hooks.
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { codeBlock, escapeHtml, renderGuide, renderText } from './markdown.ts';
import type {
  Audience,
  CatalogCount,
  CatalogEntry,
  CatalogInfo,
  CatalogKindInfo,
  CatalogPageFile,
  CatalogRow,
  CatalogWardrobe,
  CatalogWardrobeCounts,
  ClassInfo,
  ClassPage,
  DocsManifest,
  Example,
  GuideData,
  GuideRef,
  Member,
  Native,
  NativesIndex,
  NavAudience,
  Param,
  RefEntry,
  ReferenceKindInfo,
  SearchDoc,
} from '../src/docs/types.ts';
import { NATIVE_DOCUMENTED, NATIVE_EXAMPLES, NATIVE_REFUSED } from '../src/docs/types.ts';
import { joaat, modelKey } from '../src/docs/hashes.ts';
import { catalogSlug, encodeName, memberAnchor, PAGE_OBJECT_CLASS, refLabel, refUrl } from '../src/docs/names.ts';
import { CATALOG_KIND_SPECS, CATALOG_NAMES_PAGE, catalogKindSpec, catalogShard, type CatalogKindSpec } from '../src/docs/catalog-kinds.ts';

export { catalogSlug, encodeName, refUrl };

export const SITE = 'https://portal.romevi.net';

/** The reference's schema this generator reads. */
export const SCHEMA_VERSION = 2;

/* eslint-disable @typescript-eslint/no-explicit-any -- romevi-api.json is checked by its own schema */
type Json = any;

export interface Generated {
  manifest: Omit<DocsManifest, 'files' | 'groups'>;
  /** Data file name → its JSON. */
  files: Map<string, string>;
  /** Group name → its files (path inside the group → JSON), hashed and addressed together. */
  groups: Map<string, Map<string, string>>;
  /** Every address of the docs, for the sitemap. */
  urls: string[];
  warnings: string[];
}

export function plain(text: string) {
  return text
    .replace(/`([^`]*)`/g, '$1')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*_]{1,2}([^*_]+)[*_]{1,2}/g, '$1')
    .replace(/\s+/g, ' ')
    .trim();
}

/** HTML to plain text, for search. */
function text(html: string) {
  return plain(html.replace(/<[^>]+>/g, ' ').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&'));
}

interface FrontMatter {
  title: string;
  description: string;
  audience: Audience;
  order: number;
  section: string;
}

export function frontMatter(source: string): { meta: FrontMatter; body: string } {
  const match = /^---\n([\s\S]*?)\n---\n?/.exec(source);
  const meta: Record<string, string> = {};
  if (match) {
    for (const line of match[1]!.split('\n')) {
      const at = line.indexOf(':');
      if (at < 0) continue;
      meta[line.slice(0, at).trim()] = line
        .slice(at + 1)
        .trim()
        .replace(/^(['"])(.*)\1$/, '$2');
    }
  }
  return {
    meta: {
      title: meta.title ?? '',
      description: meta.description ?? '',
      audience: (meta.audience ?? 'all') as Audience,
      order: Number(meta.order ?? 0),
      section: meta.section ?? '',
    },
    body: match ? source.slice(match[0].length) : source,
  };
}

/** `owners/install.md` → `owners/install`; `owners/index.md` → `owners`; `index.md` → ``. */
export function guidePath(file: string) {
  return file.replace(/\.md$/, '').replace(/(^|\/)index$/, '');
}

/**
 * What the site shows never sends the reader to a file of a repository: a path under docs/,
 * tools/ or crates/, a README, a .rs or .toml file. The build warns where one appears.
 */
export const REPOSITORY_PATH = /(?:^|[\s`'"(])(?:docs|tools|crates)\/[\w.-]|README(?:\.md)?\b|\b[\w-]+\.(?:rs|toml)\b/;

/** The kinds that have a list page, in the order of the reference's index and the sidebar. */
const KINDS: { kind: string; key: string; title: string; description: string }[] = [
  {
    kind: 'class',
    key: 'classes',
    title: 'Classes and groups',
    description: 'Everything a script calls, by its home: `Player`, `Vehicle`, `Thread`, `Event`… Each page has the functions, methods, properties and hooks, with an example of each.',
  },
  { kind: 'manifest', key: 'manifest', title: 'Manifest keys', description: 'What a resource’s `manifest.lua` may say.' },
  { kind: 'command', key: 'commands', title: 'Commands', description: 'Console commands and server.cfg lines.' },
  { kind: 'setting', key: 'settings', title: 'Settings', description: 'The server’s own `set <name> <value>` settings.' },
  { kind: 'shape', key: 'shapes', title: 'Tables', description: 'Plain tables with named fields: what a hook hands over, options, answers.' },
  { kind: 'event', key: 'events', title: 'Events', description: 'The messages between the server and players’ games, and those the server hands the resources’ hooks.' },
  { kind: 'reason', key: 'reasons', title: 'Reasons', description: 'The words a method gives after `false`, when it could not do what it was asked.' },
  { kind: 'global', key: 'globals', title: 'Lua globals', description: 'Lua’s own names whose behaviour ROME VI defines.' },
  { kind: 'convar', key: 'convars', title: 'Convars', description: 'Settings the server itself uses that resources read with [`Server.GetSetting`](ref:function/Server.GetSetting).' },
  { kind: 'ace', key: 'aces', title: 'ACE objects', description: 'What the server checks permissions on.' },
  { kind: 'principal', key: 'principals', title: 'Principals', description: 'Who permissions are given to.' },
];

/** The name a class's object goes by in its members' signatures: `player:GetHealth()`. */
const INSTANCE: Record<string, string> = {
  InGameFunction: 'fn',
  RelationshipGroup: 'group',
  TaskGroup: 'group',
  Vector2: 'vector',
  Vector3: 'vector',
  Vector4: 'vector',
};
const instanceOf = (cls: string) => INSTANCE[cls] ?? cls[0]!.toLowerCase() + cls.slice(1);

const OPERATORS: Record<string, string> = { add: '+', sub: '-', mul: '*', div: '/', mod: '%', pow: '^', unm: '-', idiv: '//', concat: '..', len: '#', eq: '==', lt: '<', le: '<=' };


function readJson(path: string): Json {
  return JSON.parse(readFileSync(path, 'utf8'));
}

function listMarkdown(dir: string, prefix = ''): string[] {
  if (!existsSync(dir)) return [];
  const out: string[] = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.isDirectory()) out.push(...listMarkdown(join(dir, entry.name), `${prefix}${entry.name}/`));
    else if (entry.name.endsWith('.md')) out.push(`${prefix}${entry.name}`);
  }
  return out.sort();
}

/** Every id of the reference: classes, their members, and every other entry, natives included. */
export function referenceIds(api: Json): Set<string> {
  const ids = new Set<string>();
  for (const c of api.classes) {
    ids.add(c.id);
    for (const key of ['properties', 'functions', 'methods', 'hooks']) for (const m of c[key]) ids.add(m.id);
  }
  for (const { key } of KINDS) if (key !== 'classes') for (const e of api[key]) ids.add(e.id);
  for (const p of api.page) ids.add(p.id);
  for (const n of api.natives.entries) ids.add(n.id);
  return ids;
}

export function generate(contentDir: string, pagesDir: string): Generated {
  const warnings: string[] = [];
  const warn = (m: string) => warnings.push(m);
  const files = new Map<string, string>();
  const urls: string[] = ['/docs'];
  const put = (name: string, value: unknown) => files.set(name, JSON.stringify(value));

  const api: Json = readJson(join(contentDir, 'romevi-api.json'));
  if (api.schema_version !== SCHEMA_VERSION) throw new Error(`romevi-api.json is of schema version ${api.schema_version}; the site reads version ${SCHEMA_VERSION}`);
  const nav: Json[] = readJson(join(contentDir, 'nav.json'));
  const source = existsSync(join(contentDir, 'SOURCE.json')) ? readJson(join(contentDir, 'SOURCE.json')) : {};

  // Every id the reference has, for links.
  const ids = referenceIds(api);
  const resolveRef = (id: string) => (ids.has(id) ? refUrl(id) : undefined);

  // Guides: romevi-server's, then the portal's own.
  const siteDir = join(contentDir, 'site');
  type Loaded = { ref: GuideRef; body: string; file: string; dir: string };
  const guides = new Map<string, Loaded>();
  const load = (dir: string, file: string, own: boolean) => {
    const { meta, body } = frontMatter(readFileSync(join(dir, file), 'utf8').replace(/\r\n/g, '\n'));
    const path = guidePath(file);
    const key = own ? `own/${file}` : file;
    const ref: GuideRef = {
      path,
      url: path ? `/docs/${path}` : '/docs',
      title: meta.title,
      description: meta.description,
      audience: meta.audience,
      section: meta.section,
      file: `guide/${path || 'index'}.json`,
    };
    if (!meta.title) warn(`${file}: no title in its front matter`);
    guides.set(key, { ref, body, file, dir });
  };
  for (const file of listMarkdown(siteDir)) load(siteDir, file, false);
  for (const file of listMarkdown(pagesDir)) load(pagesDir, file, true);
  const guideUrl = (file: string) => guides.get(file)?.ref.url;

  // Words the site must not show: a repository's files.
  const shown = (where: string, html: string) => {
    const m = REPOSITORY_PATH.exec(text(html));
    if (m) warn(`${where}: names a file of the repository (${m[0].trim()})`);
  };

  const searchDocs: SearchDoc[] = [];
  const anchors = new Map<string, Set<string>>();
  const links: { from: string; url: string }[] = [];
  for (const { ref, body, file } of guides.values()) {
    const rendered = renderGuide(body, { file, resolveRef, guideUrl, warn });
    const data: GuideData = { html: rendered.html, headings: rendered.headings };
    put(ref.file, data);
    shown(file, rendered.html);
    anchors.set(ref.url, rendered.ids);
    for (const m of rendered.html.matchAll(/href="(\/docs[^"#]*)#([^"]+)"/g)) links.push({ from: file, url: `${m[1]}#${m[2]}` });
    if (ref.url !== '/docs') urls.push(ref.url);
    const [intro, ...parts] = rendered.parts[0]?.heading ? [{ text: '' }, ...rendered.parts] : rendered.parts;
    searchDocs.push({ t: ref.title, u: ref.url, k: 'guide', s: ref.description, x: (intro?.text ?? '').slice(0, 600), a: ref.audience });
    for (const part of parts as { id: string; heading: string; text: string }[]) {
      searchDocs.push({ t: part.heading, u: `${ref.url}#${part.id}`, k: 'section', s: ref.title, x: part.text.slice(0, 1200), a: ref.audience });
    }
  }
  for (const { from, url } of links) {
    const [page, anchor] = url.split('#');
    if (anchors.has(page!) && !anchors.get(page!)!.has(anchor!)) warn(`${from}: a link to ${url}, which has no such heading`);
  }

  // The sidebar, from _nav.yml.
  const byFile = (file: string) => {
    const g = guides.get(file);
    if (!g) throw new Error(`_nav.yml lists ${file}, which is not in the synced pages`);
    return g.ref;
  };
  const homeEntry = nav.find((n) => n.path);
  const home = byFile(homeEntry?.path ?? 'index.md');
  const audiences: NavAudience[] = nav
    .filter((n) => n.audience)
    .map((n) => ({
      id: n.audience,
      title: n.title,
      sections: n.sections.map((s: Json) => ({ title: s.title, pages: s.pages.map(byFile) })),
    }));
  const listed = new Set(audiences.flatMap((a) => a.sections.flatMap((s) => s.pages.map((p) => p.url))).concat(home.url));
  for (const [key, { ref, file }] of guides) {
    if (!listed.has(ref.url) && !key.startsWith('own/')) warn(`${file} is not in _nav.yml`);
  }
  const extra = [...guides.entries()].filter(([k]) => k.startsWith('own/')).map(([, g]) => g.ref);

  /* The reference, natives aside. */

  const md = (value: string | null | undefined, inline = false) => renderText(value ?? '', { resolveRef }, inline);
  const code = (value: string) => `<code>${escapeHtml(value)}</code>`;
  const refLink = (id: string | null) => (id && ids.has(id) ? `<a href="${refUrl(id)}" data-ref="${id.slice(4)}"><code>${escapeHtml(refLabel(id))}</code></a>` : id ? code(refLabel(id)) : '');
  const classNames = new Set<string>(api.classes.map((c: Json) => c.name));
  const shapeNames = new Set<string>(api.shapes.map((s: Json) => s.name));

  /** A type as HTML, the classes and tables in it linked: `Player?`, `Vehicle|Ped|nil`, `PlayerHit`. */
  const typeHtml = (type: string | null | undefined) =>
    (type ?? '')
      .split(/([A-Za-z_][A-Za-z0-9_]*)/)
      .map((part, i) => {
        if (i % 2 === 0) return escapeHtml(part);
        if (classNames.has(part)) return `<a href="/docs/reference/class/${part}">${part}</a>`;
        if (shapeNames.has(part)) return `<a href="/docs/reference/shape/${part}">${part}</a>`;
        if (part === 'reason') return `<a href="/docs/reference/reason">${part}</a>`;
        return part;
      })
      .join('');
  /** The class and table names a type mentions. */
  const typeWords = (type: string | null | undefined) => (type ?? '').match(/[A-Za-z_][A-Za-z0-9_]*/g) ?? [];

  const param = (p: Json): Param => ({
    name: p.name,
    type: typeHtml(p.type ?? ''),
    optional: p.optional || undefined,
    variadic: p.variadic || undefined,
    doc: md(p.doc, true),
    choices: p.choices?.length ? p.choices : undefined,
  });
  const returns = (list: Json[] | undefined) => (list ?? []).map((x: Json) => ({ type: typeHtml(x.type), name: x.name ?? undefined, doc: md(x.doc, true) }));
  const examples = (list: Json[] | undefined): Example[] =>
    (list ?? []).map((e) => ({
      title: e.title,
      html: codeBlock(e.lua.replace(/\n$/, ''), 'lua', e.page ? 'Lua, in the resource' : undefined),
      page: e.page ? codeBlock(e.page.replace(/\n$/, ''), 'js', 'JavaScript, in the page') : undefined,
    }));
  const see = (e: Json) =>
    (e.see ?? []).filter((id: string) => {
      if (!ids.has(id)) warn(`${e.id}: "see" names ${id}, which is not in the reference`);
      return ids.has(id);
    });
  const argList = (list: Json[]) => list.map((p: Json) => `${p.variadic ? '...' : p.name}${p.optional && !p.variadic ? '?' : ''}: ${p.type}`).join(', ');
  const arrow = (list: Json[] | undefined) => {
    const r = (list ?? []).map((x: Json) => x.type).filter((t: string) => t && t !== 'void');
    return r.length ? ` → ${r.join(', ')}` : '';
  };

  // Who uses each table, and who gives each reason: shown on their pages.
  const shapeUsers = new Map<string, Set<string>>();
  const reasonUsers = new Map<string, string[]>();
  const noteUses = (id: string, types: (string | null | undefined)[]) => {
    for (const t of types) {
      for (const w of typeWords(t)) {
        if (!shapeNames.has(w)) continue;
        if (!shapeUsers.has(w)) shapeUsers.set(w, new Set());
        shapeUsers.get(w)!.add(id);
      }
    }
  };

  /** One member of a class, as its page shows it. */
  const member = (c: Json, m: Json, kind: string): Member => {
    const side = m.id.includes('@') ? m.id.slice(m.id.indexOf('@') + 1) : null;
    const owner = kind === 'page' ? PAGE_OBJECT_CLASS : c.name;
    let signature: string;
    if (kind === 'property' || (kind === 'page' && m.kind === 'property')) {
      const holder = kind === 'page' || c.kind === 'group' ? owner : instanceOf(owner);
      signature = `${holder}.${m.name}: ${m.type}`;
    } else if (kind === 'method') {
      signature = `${instanceOf(owner)}:${m.name}(${argList(m.params)})${arrow(m.returns)}`;
    } else if (kind === 'hook') {
      const before = m.params.length ? `${argList(m.params)}, ` : '';
      signature = `${owner}.${m.name}(${before}function(${m.args.map((a: Json) => a.name).join(', ')}) end)`;
    } else if (kind === 'call') {
      signature = `${owner}(${argList(m.params)})${arrow(m.returns)}`;
    } else if (kind === 'page') {
      signature = `${owner}.${m.name}(${argList(m.params ?? [])})${m.type && m.type !== 'void' ? ` → ${m.type}` : ''}`;
    } else {
      signature = `${owner}.${m.name}(${argList(m.params)})${arrow(m.returns)}`;
    }
    const reasons: string[] = m.reasons ?? [];
    for (const r of reasons) {
      if (!reasonUsers.has(r)) reasonUsers.set(r, []);
      reasonUsers.get(r)!.push(m.id);
    }
    noteUses(m.id, [m.type, ...(m.params ?? []).map((p: Json) => p.type), ...(m.args ?? []).map((p: Json) => p.type), ...(m.returns ?? []).map((x: Json) => x.type)]);
    return {
      id: m.id,
      kind,
      name: m.name,
      anchor: kind === 'call' ? 'call' : memberAnchor(kind, m.name, side),
      sides: m.sides ?? c.sides ?? [],
      signature,
      summary: md(m.summary, true),
      description: md(m.description),
      params: (m.params ?? []).map(param),
      args: (m.args ?? []).map(param),
      returns: kind === 'page' ? (m.kind === 'function' && m.type && m.type !== 'void' ? [{ type: typeHtml(m.type), doc: '' }] : []) : kind === 'property' ? [] : returns(m.returns),
      reasons,
      waits: !!m.waits,
      asks: !!m.asks,
      examples: examples(m.examples),
      see: see(m),
      since: m.since ?? null,
    };
  };

  const byName = new Map<string, Json>(api.classes.map((c: Json) => [c.name, c]));
  const chain = (c: Json) => {
    const out: Json[] = [];
    for (let at = c.extends ? byName.get(c.extends) : undefined; at && !out.includes(at); at = at.extends ? byName.get(at.extends) : undefined) out.push(at);
    return out;
  };

  const classPages: ClassPage[] = [];
  const classes: ClassInfo[] = [];
  const classSearch: SearchDoc[] = [];
  for (const c of [...api.classes].sort((a: Json, b: Json) => a.name.localeCompare(b.name))) {
    const page: Json[] = c.name === PAGE_OBJECT_CLASS ? api.page : [];
    const cls: ClassPage = {
      id: c.id,
      name: c.name,
      kind: c.kind,
      sides: c.sides,
      extends: chain(c).map((a) => a.name),
      summary: md(c.summary, true),
      description: md(c.description),
      call: c.call ? member(c, { ...c.call, name: c.name }, 'call') : null,
      operators: (c.operators ?? []).map((o: Json) => ({ op: o.op, symbol: OPERATORS[o.op] ?? o.op, with: o.with ?? null, returns: o.returns })),
      properties: c.properties.map((m: Json) => member(c, m, 'property')),
      functions: c.functions.map((m: Json) => member(c, m, 'function')),
      methods: c.methods.map((m: Json) => member(c, m, 'method')),
      hooks: c.hooks.map((m: Json) => member(c, m, 'hook')),
      page: page.map((m: Json) => member(c, m, 'page')),
      inherited: chain(c).map((a) => ({
        from: a.name,
        members: [...a.properties.map((m: Json) => ['property', m]), ...a.methods.map((m: Json) => ['method', m])].map(([kind, m]) => ({ id: m.id, kind, name: m.name, summary: md(m.summary, true) })),
      })),
      shapes: [],
      examples: examples(c.examples),
      see: see(c),
    };
    if (c.call) cls.call!.examples = examples(c.call.examples);
    classPages.push(cls);
    const file = `class/${c.name}.json`;
    classes.push({
      name: c.name,
      kind: c.kind,
      sides: c.sides,
      summary: cls.summary,
      extends: c.extends ?? null,
      file,
      counts: { property: cls.properties.length, function: cls.functions.length, method: cls.methods.length, hook: cls.hooks.length, page: cls.page.length },
    });
    const url = refUrl(c.id);
    urls.push(url);
    classSearch.push({ t: c.name, u: url, k: 'class', s: text(cls.summary), x: text(cls.description).slice(0, 400) });
    for (const m of [...cls.properties, ...cls.functions, ...cls.methods, ...cls.hooks, ...cls.page]) {
      const inGame = m.id.endsWith('@ingame');
      const title = m.kind === 'page' ? `${PAGE_OBJECT_CLASS}.${m.name}` : `${c.name}${m.kind === 'method' ? ':' : '.'}${m.name}`;
      const where = m.kind === 'page' ? 'In the page: ' : inGame ? 'In a game: ' : '';
      classSearch.push({ t: title, n: m.name, u: refUrl(m.id), k: m.kind, s: where + text(m.summary), x: text(m.description).slice(0, 400) });
    }
  }

  const reference: RefEntry[] = [];
  const base = (e: Json, kind: string): RefEntry => ({
    id: e.id,
    kind,
    name: e.name ?? e.object,
    summary: md(e.summary, true),
    description: md(e.description),
    sides: [],
    group: '',
    params: [],
    returns: [],
    fields: [],
    examples: [],
    facts: [],
    see: see(e),
    since: e.since ?? null,
  });

  for (const s of api.shapes) {
    const r = base(s, 'shape');
    r.group = 'Tables';
    r.fields = s.fields.map(param);
    noteUses(s.id, s.fields.map((f: Json) => f.type));
    reference.push(r);
  }
  // The tables each class's members use, and the tables those use, on the class's page.
  const shapeEntries = new Map(reference.filter((r) => r.kind === 'shape').map((r) => [r.name, r]));
  for (const cls of classPages) {
    const own = new Set([cls.id, ...[cls.call, ...cls.properties, ...cls.functions, ...cls.methods, ...cls.hooks, ...cls.page].filter(Boolean).map((m) => m!.id)]);
    const used: string[] = [];
    for (const [shape, users] of shapeUsers) if ([...users].some((u) => own.has(u))) used.push(shape);
    for (let i = 0; i < used.length; i++) {
      for (const [shape, users] of shapeUsers) if (users.has(`ref:shape/${used[i]}`) && !used.includes(shape)) used.push(shape);
    }
    cls.shapes = used.sort().map((name) => shapeEntries.get(name)!).filter(Boolean);
  }
  for (const r of reference) {
    const users = [...(shapeUsers.get(r.name) ?? [])].filter((id) => id !== r.id).sort();
    if (users.length) r.facts.push(['Used by', users.map(refLink).join(', ')]);
  }
  for (const reason of api.reasons) {
    const r = base(reason, 'reason');
    r.group = 'Reasons';
    r.signature = `false, '${reason.name}'`;
    const givers = reasonUsers.get(reason.name) ?? [];
    if (givers.length) r.facts.push(['Given by', givers.map(refLink).join(', ')]);
    reference.push(r);
  }
  for (const g of api.globals) {
    const r = base(g, 'global');
    r.group = 'Lua globals';
    r.sides = g.sides;
    r.params = g.params.map(param);
    r.returns = returns(g.returns);
    r.examples = examples(g.examples);
    r.signature = `${g.name}(${argList(g.params)})${arrow(g.returns)}`;
    reference.push(r);
  }
  const EVENT_GROUPS: Record<string, string> = { resources: 'Handed to the resources’ hooks', game: 'The server tells games', internal: 'Between games and the server' };
  for (const e of api.events) {
    const r = base(e, 'event');
    r.sides = [e.audience];
    r.group = EVENT_GROUPS[e.audience] ?? e.audience;
    r.params = e.args.map(param);
    r.fields = e.fields.map(param);
    if (e.source) r.facts.push(['Comes from', md(e.source, true)]);
    const hooks = r.see.filter((id) => id.startsWith('ref:hook/'));
    if (e.audience === 'resources' && hooks.length) r.facts.push(['Scripts hear it with', hooks.map(refLink).join(', ')]);
    reference.push(r);
  }
  for (const c of api.commands) {
    const r = base(c, 'command');
    r.sides = c.contexts;
    r.status = c.status;
    r.group = c.group ?? 'Other';
    r.signature = c.usage;
    r.params = c.params.map(param);
    r.fields = c.options.map((o: Json) => ({ name: o.name, type: escapeHtml(o.value ?? ''), doc: md(o.doc, true) }));
    if (c.aliases.length) r.facts.push(['Also', c.aliases.map((a: string) => code(a)).join(', ')]);
    if (c.ace) r.facts.push(['Permission', ids.has(`ref:ace/${c.ace}`) ? refLink(`ref:ace/${c.ace}`) : code(c.ace)]);
    if (c.default) r.facts.push(['Default', code(c.default)]);
    r.facts.push(['Takes effect', c.live ? 'At once, while the server runs' : 'On the next start']);
    if (c.console) r.facts.push(['Change it live with', code(c.console)]);
    if (c.example) r.examples.push({ title: 'In server.cfg', html: codeBlock(c.example, 'cfg') });
    reference.push(r);
  }
  const SETTING_GROUPS: Record<string, string> = { active: 'Settings', ignored: 'Ignored', refused: 'No longer settings' };
  for (const s of api.settings) {
    const r = base(s, 'setting');
    r.status = s.status;
    r.group = SETTING_GROUPS[s.status] ?? s.status;
    r.signature = `set ${s.name} <${s.type}>`;
    r.facts.push(['Takes', md(s.takes, true)]);
    if (s.range) r.facts.push(['Range', `${s.range.min} to ${s.range.max}${s.range.unit ? ` ${s.range.unit}` : ''}`]);
    if (s.default) r.facts.push(['Default', code(s.default)]);
    r.facts.push(['Takes effect', s.live ? 'At once, while the server runs' : 'On the next start']);
    if (s.console) r.facts.push(['Change it live with', code(s.console)]);
    if (s.convar) r.facts.push(['Scripts', `Resources read it with ${refLink('ref:function/Server.GetSetting')} too`]);
    if (s.example) r.examples.push({ title: 'In server.cfg', html: codeBlock(s.example, 'cfg') });
    reference.push(r);
  }
  for (const c of api.convars) {
    const r = base(c, 'convar');
    r.group = 'Convars';
    r.signature = `Server.GetSetting('${c.name}'${c.default ? `, ${/^-?\d+(\.\d+)?$/.test(c.default) ? c.default : `'${c.default}'`}` : ''})`;
    r.facts.push(['Type', escapeHtml(c.type)]);
    if (c.default) r.facts.push(['Default', code(c.default)]);
    if (c.setting) r.facts.push(['Setting', refLink(c.setting)]);
    reference.push(r);
  }
  const MANIFEST_GROUPS: Record<string, string> = { read: 'Keys', 'ignored-with-note': 'Ignored, with a warning', ignored: 'Ignored' };
  for (const m of api.manifest) {
    const r = base(m, 'manifest');
    r.status = m.status;
    r.group = MANIFEST_GROUPS[m.status] ?? m.status;
    r.facts.push(['Takes', md(m.takes, true)]);
    if (m.aliases.length) r.facts.push(['Also', m.aliases.map((a: string) => code(a)).join(', ')]);
    if (m.example) r.examples.push({ title: 'In manifest.lua', html: codeBlock(m.example, 'lua') });
    reference.push(r);
  }
  for (const a of api.aces) {
    const r = base(a, 'ace');
    r.group = a.object.startsWith('command') ? 'Commands' : 'Other';
    if (a.allowed_by_default.length) r.facts.push(['Allowed by default', a.allowed_by_default.map((p: string) => refLink(`ref:principal/${p}`)).join(', ')]);
    if (a.command) r.facts.push(['Command', refLink(a.command)]);
    reference.push(r);
  }
  for (const p of api.principals) {
    const r = base(p, 'principal');
    r.group = 'Principals';
    reference.push(r);
  }
  for (const r of reference) {
    r.facts = r.facts.filter(([, v]) => v);
    urls.push(refUrl(r.id));
  }
  put('reference.json', reference);
  for (const cls of classPages) put(`class/${cls.name}.json`, cls);

  const referenceKinds: ReferenceKindInfo[] = KINDS.map((k) => ({
    kind: k.kind,
    title: k.title,
    description: md(k.description, true),
    count: api[k.key].length,
  }));
  for (const k of KINDS) urls.push(`/docs/reference/${k.kind}`);
  urls.push('/docs/reference');

  searchDocs.push(...classSearch);
  for (const r of reference) {
    searchDocs.push({ t: r.name, u: refUrl(r.id), k: r.kind, s: text(r.summary), x: text(r.description).slice(0, 400) });
  }

  for (const cls of classPages) {
    shown(cls.id, cls.summary + cls.description);
    for (const m of [cls.call, ...cls.properties, ...cls.functions, ...cls.methods, ...cls.hooks, ...cls.page]) {
      if (m) shown(m.id, m.summary + m.description + m.params.map((p) => p.doc).join(' ') + m.args.map((p) => p.doc).join(' ') + m.returns.map((x) => x.doc).join(' '));
    }
  }
  for (const r of reference) shown(r.id, r.summary + r.description + r.params.map((p) => p.doc).join(' ') + r.fields.map((p) => p.doc).join(' '));

  // Natives: a compact index, then each domain in full.
  const domains: string[] = [];
  const confidences: string[] = [];
  const indexOf = (list: string[], v: string) => {
    let i = list.indexOf(v);
    if (i < 0) i = list.push(v) - 1;
    return i;
  };
  const rows: NativesIndex['rows'] = [];
  const byDomain = new Map<string, Native[]>();
  for (const n of api.natives.entries) {
    const flags = (n.fully_documented ? NATIVE_DOCUMENTED : 0) | (n.refused ? NATIVE_REFUSED : 0) | (n.examples.length ? NATIVE_EXAMPLES : 0);
    rows.push([n.name, indexOf(domains, n.domain), n.hash.slice(2), indexOf(confidences, n.confidence), flags, n.aliases.join(' ')]);
    const native: Native = {
      name: n.name,
      domain: n.domain,
      hash: n.hash,
      params: n.params,
      returns: n.returns,
      confidence: n.confidence,
      aliases: n.aliases,
      refused: n.refused,
      documented: n.fully_documented,
      examples: examples(n.examples),
    };
    if (!byDomain.has(n.domain)) byDomain.set(n.domain, []);
    byDomain.get(n.domain)!.push(native);
    urls.push(`/docs/natives/${n.name}`);
  }
  const index: NativesIndex = { domains, confidences, rows };
  put('natives-index.json', index);
  for (const [domain, list] of byDomain) put(`natives/${domain}.json`, list);
  urls.push('/docs/natives');

  // The game catalog, when scripts/sync-docs.py has copied one in.
  const { catalog, groups } = generateCatalog(join(contentDir, 'catalog'), urls, searchDocs);
  urls.push('/docs/catalog');
  put('search.json', searchDocs);

  return {
    manifest: {
      home,
      audiences,
      extra,
      referenceKinds,
      classes,
      natives: {
        count: api.natives.count,
        callable: api.natives.callable,
        documented: api.natives.fully_documented,
        gameBuild: api.game_build,
        rule: md(api.natives.fully_documented_rule, true),
        domains: domains.length,
      },
      catalog,
      source: { commit: source.commit ?? null, date: source.commit_date ?? null },
    },
    files,
    groups,
    urls,
    warnings,
  };
}

/* The game catalog. */

/** 00 to ff: the shards of a kind's files by the first two hex digits of a hash. */
const HEX_PREFIXES = Array.from({ length: 256 }, (_, i) => i.toString(16).padStart(2, '0'));

/** The fields a list shows of an entry: the page files' and the search API's rows. */
export function catalogRow(e: CatalogEntry): CatalogRow {
  const row: CatalogRow = { name: e.name, hash: e.hash };
  if (e.joaat) row.joaat = e.joaat;
  if (e.display_name) row.display_name = e.display_name;
  if (e.class) row.class = e.class;
  if (e.character) row.character = e.character;
  if (e.image) row.image = e.image;
  if (e.swatch) row.swatch = e.swatch;
  return row;
}

/**
 * A kind's details (`<kind>-details.jsonl`, one line an entry: `{slug, field: value…}`): fields
 * only an entry's own page shows, such as a ped's wardrobe. catalog.json keeps a summary of each
 * (for the lists and the API); the entry shards get the details in its place.
 */
export function readCatalogDetails(dir: string, kind: string): Map<string, Record<string, unknown>> {
  const path = join(dir, `${kind}-details.jsonl`);
  const out = new Map<string, Record<string, unknown>>();
  if (!existsSync(path)) return out;
  for (const line of readFileSync(path, 'utf8').split('\n')) {
    if (!line.trim()) continue;
    const { slug, ...fields } = JSON.parse(line) as { slug: string } & Record<string, unknown>;
    out.set(slug, fields);
  }
  return out;
}

/** The entries as their pages show them: each detail in place of its summary, a summary with no detail left out. */
function withDetails(entries: CatalogEntry[], details: Map<string, Record<string, unknown>>): CatalogEntry[] {
  if (!details.size) return entries;
  const fields = new Set([...details.values()].flatMap((d) => Object.keys(d)));
  return entries.map((e) => {
    const full: Record<string, unknown> = { ...e };
    const own = details.get(e.name ?? e.hash);
    for (const f of fields) {
      if (own && f in own) full[f] = own[f];
      else delete full[f];
    }
    return full as unknown as CatalogEntry;
  });
}

/** How many entries have a wardrobe, their outfits and the pieces those hold. */
function wardrobeCounts(entries: CatalogEntry[]): CatalogWardrobeCounts | undefined {
  const all = entries.map((e) => e.wardrobe).filter((w): w is CatalogWardrobe => !!w && Array.isArray(w.outfits));
  if (!all.length) return undefined;
  return {
    peds: all.length,
    outfits: all.reduce((n, w) => n + w.outfits.length, 0),
    named: all.reduce((n, w) => n + w.outfits.filter((o) => o[1]).length, 0),
    pieces: all.reduce((n, w) => n + w.outfits.reduce((m, o) => m + o[5].length, 0), 0),
  };
}

/** Each value of a field and how many entries have it, most common first. */
function counts(values: (string | undefined)[]): CatalogCount[] {
  const map = new Map<string, number>();
  for (const v of values) if (v) map.set(v, (map.get(v) ?? 0) + 1);
  return [...map].map(([value, count]) => ({ value, count })).sort((a, b) => b.count - a.count || (a.value < b.value ? -1 : 1));
}

/**
 * The catalog's kinds, from catalog.json's lists and the names files (`<kind>.txt`) beside it,
 * in the order the data has them (scripts/sync-docs.py sorts them): a group of files each.
 */
export function generateCatalog(dir: string, urls: string[], searchDocs: SearchDoc[]): { catalog: CatalogInfo | null; groups: Map<string, Map<string, string>> } {
  const groups = new Map<string, Map<string, string>>();
  if (!existsSync(join(dir, 'catalog.json'))) return { catalog: null, groups };
  const data: Json = readJson(join(dir, 'catalog.json'));
  const lists = Object.keys(data).filter((k) => Array.isArray(data[k]));
  const names = readdirSync(dir).filter((f) => f.endsWith('.txt')).map((f) => f.slice(0, -4));
  const order = CATALOG_KIND_SPECS.map((k) => k.kind);
  const rank = (kind: string) => (order.includes(kind) ? order.indexOf(kind) : order.length);
  const present = [...new Set([...lists, ...names])].sort((a, b) => rank(a) - rank(b) || (a < b ? -1 : 1));

  const kinds: CatalogKindInfo[] = [];
  for (const kind of present) {
    const fromNames = names.includes(kind);
    const known = catalogKindSpec(kind);
    // A names file is a names kind, whatever its spec says.
    const spec: CatalogKindSpec = fromNames && known.rows !== 'names' ? { ...known, rows: 'names', pageSize: CATALOG_NAMES_PAGE } : known;
    const group = new Map<string, string>();
    const put = (name: string, value: unknown) => group.set(name, JSON.stringify(value));
    let items: (CatalogRow | string)[];
    let info: Omit<CatalogKindInfo, keyof CatalogKindSpec | 'count' | 'pages' | 'group'>;
    if (fromNames) {
      const list = readFileSync(join(dir, `${kind}.txt`), 'utf8').split('\n').map((n) => n.trim()).filter(Boolean);
      // Keys are hashes of the names, worked out in the browser; the few that are not are kept.
      const odd: Record<string, [string, string | null]> = existsSync(join(dir, `${kind}-keys.json`)) ? readJson(join(dir, `${kind}-keys.json`)) : {};
      const byKey = new Map<string, Record<string, string>>();
      const byJoaat = new Map<string, Record<string, string>>();
      const add = (map: Map<string, Record<string, string>>, hash: string, name: string) => {
        const prefix = hash.slice(2, 4).toLowerCase();
        if (!map.has(prefix)) map.set(prefix, {});
        map.get(prefix)![hash] = name;
      };
      items = list.map((name) => {
        const keys = odd[name];
        const key = keys?.[0] ?? modelKey(name);
        const hash = keys?.[1] ?? joaat(name);
        add(byKey, key, name);
        add(byJoaat, hash, name);
        return keys ? { name, hash: key, joaat: hash } : name;
      });
      // Every prefix has its file, empty or not: a missing file would be answered with the site's page.
      for (const prefix of HEX_PREFIXES) {
        put(`k/${prefix}.json`, byKey.get(prefix) ?? {});
        put(`j/${prefix}.json`, byJoaat.get(prefix) ?? {});
      }
      info = { named: list.length, images: 0, entries: 'none', classes: [], characters: [] };
    } else {
      const entries: CatalogEntry[] = data[kind];
      if (!entries.length) continue;
      items = entries.map(catalogRow);
      const full = withDetails(entries, readCatalogDetails(dir, kind));
      const shards = new Map<string, CatalogEntry[]>();
      for (const e of full) {
        const shard = catalogShard(entries.length, joaat(e.name ?? e.hash));
        if (!shards.has(shard)) shards.set(shard, []);
        shards.get(shard)!.push(e);
      }
      if (shards.has('all')) put('e/all.json', shards.get('all'));
      else for (const prefix of HEX_PREFIXES) put(`e/${prefix}.json`, shards.get(prefix) ?? []);
      info = {
        named: entries.filter((e) => e.name).length,
        images: entries.filter((e) => e.image).length,
        entries: shards.has('all') ? 'all' : 'shards',
        classes: counts(entries.map((e) => e.class)),
        characters: counts(entries.map((e) => e.character)),
      };
      const wardrobes = wardrobeCounts(full);
      if (wardrobes) info.wardrobes = wardrobes;
      urls.push(`/docs/catalog/${kind}`);
      if (spec.search) {
        for (const e of entries) {
          const slug = catalogSlug(e);
          urls.push(`/docs/catalog/${kind}/${slug}`);
          searchDocs.push({
            t: e.display_name || e.name || e.hash,
            u: `/docs/catalog/${kind}/${slug}`,
            k: spec.singular,
            s: [e.display_name ? e.name : null, e.class].filter(Boolean).join(' · '),
            x: [e.hash, e.joaat].filter(Boolean).join(' '),
          });
        }
      }
    }
    if (!items.length) continue;
    if (fromNames) urls.push(`/docs/catalog/${kind}`);
    const pages = Math.ceil(items.length / spec.pageSize);
    for (let n = 1; n <= pages; n++) {
      const page: CatalogPageFile = { items: items.slice((n - 1) * spec.pageSize, n * spec.pageSize) };
      put(`p/${n}.json`, page);
    }
    const name = `catalog-${kind}`;
    groups.set(name, group);
    kinds.push({ ...spec, ...info, count: items.length, pages, group: name });
  }
  return { catalog: { gameBuild: data.game_build ?? '', kinds }, groups };
}
