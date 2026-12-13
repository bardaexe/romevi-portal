/*
 * Makes the docs site's data from web/content (copied from romevi-server by
 * scripts/sync-docs.py) and web/docs-pages (the portal's own pages):
 *
 *   guide/<path>.json       a guide's HTML and headings
 *   reference.json          every reference entry but the natives, Markdown already HTML
 *   natives-index.json      every native in a few columns: what the list and search need
 *   natives/<NS>.json       one namespace's natives in full
 *   search.json             guides by part and reference entries, for the search box
 *   catalog/<kind>.json     the game catalog, one kind per file, when there is one
 *   catalog/objects-*.json  the objects' names in chunks, and their keys by first two hex digits
 *
 * plus the manifest (the sidebar and the files' names) that goes into the bundle.
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { codeBlock, escapeHtml, renderGuide, renderText } from './markdown.ts';
import type {
  Audience,
  CatalogEntry,
  CatalogInfo,
  CatalogKindInfo,
  DocsManifest,
  Example,
  GuideData,
  GuideRef,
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
import { catalogSlug, encodeName, pascalOf, refUrl } from '../src/docs/names.ts';

export { catalogSlug, encodeName, pascalOf, refUrl };

export const SITE = 'https://portal.romevi.net';

/* eslint-disable @typescript-eslint/no-explicit-any -- romevi-api.json is checked by its own schema */
type Json = any;

export interface Generated {
  manifest: Omit<DocsManifest, 'files'>;
  /** Data file name → its JSON. */
  files: Map<string, string>;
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

const FUNCTION_GROUPS: Record<string, string> = {
  'runtime.api.toml': 'Runtime: threads, timers, values',
  'api.api.toml': 'Resources, events and commands',
  'peds.api.toml': 'Peds',
  'vehicles.api.toml': 'Vehicles',
  'objects.api.toml': 'Objects and doors',
  'storage.api.toml': 'Saving data',
  'blasts.api.toml': 'Explosions and fire',
  'presence.api.toml': 'Discord presence',
  'natives.api.toml': 'Game natives',
  'nui.api.toml': 'Pages (NUI)',
  'ingame/server.api.toml': 'In-game functions',
  'ingame/game.api.toml': 'In players’ games',
};

const KINDS: { kind: string; key: string; title: string; description: string }[] = [
  { kind: 'function', key: 'functions', title: 'Functions', description: 'Lua globals of server scripts, in-game functions and legacy client scripts.' },
  { kind: 'event', key: 'events', title: 'Events', description: 'What resources hear, what the server tells games, and what passes between them.' },
  { kind: 'command', key: 'commands', title: 'Commands', description: 'Console commands and server.cfg lines.' },
  { kind: 'setting', key: 'settings', title: 'Settings', description: 'The server’s own `set <name> <value>` settings.' },
  { kind: 'manifest', key: 'manifest', title: 'Manifest keys', description: 'What a resource’s manifest.lua may say, and what is ignored.' },
  { kind: 'class', key: 'classes', title: 'Classes', description: 'Types of values scripts get.' },
  { kind: 'convar', key: 'convars', title: 'Convars', description: 'Variables resources read with GetConvar that the server itself uses.' },
  { kind: 'ace', key: 'aces', title: 'ACE objects', description: 'What the server checks permissions on.' },
  { kind: 'principal', key: 'principals', title: 'Principals', description: 'Who permissions are given to.' },
];

const CATALOG_TITLES: Record<string, string> = { vehicles: 'Vehicles', weapons: 'Weapons', weapon_specs: 'Weapon specs', peds: 'Peds' };
const CATALOG_SINGULAR: Record<string, string> = { vehicles: 'vehicle', weapons: 'weapon', weapon_specs: 'weapon spec', peds: 'ped' };
/** Object names per file: about 0.5 MB, 70 KB compressed. */
const OBJECT_CHUNK = 20_000;
export const CATALOG_KINDS = Object.keys(CATALOG_TITLES);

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

export function generate(contentDir: string, pagesDir: string): Generated {
  const warnings: string[] = [];
  const warn = (m: string) => warnings.push(m);
  const files = new Map<string, string>();
  const urls: string[] = ['/docs'];
  const put = (name: string, value: unknown) => files.set(name, JSON.stringify(value));

  const api: Json = readJson(join(contentDir, 'romevi-api.json'));
  const nav: Json[] = readJson(join(contentDir, 'nav.json'));
  const source = existsSync(join(contentDir, 'SOURCE.json')) ? readJson(join(contentDir, 'SOURCE.json')) : {};

  // Every id the reference has, for links.
  const ids = new Set<string>();
  for (const { key } of KINDS) for (const e of api[key]) ids.add(e.id);
  for (const n of api.natives.entries) ids.add(n.id);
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

  const searchDocs: SearchDoc[] = [];
  const anchors = new Map<string, Set<string>>();
  const links: { from: string; url: string }[] = [];
  for (const { ref, body, file } of guides.values()) {
    const rendered = renderGuide(body, { file, resolveRef, guideUrl, warn });
    const data: GuideData = { html: rendered.html, headings: rendered.headings };
    put(ref.file, data);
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
    if (!g) throw new Error(`_nav.yml lists ${file}, which is not in docs/site`);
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

  // The reference, natives aside.
  const reference: RefEntry[] = [];
  const md = (text: string | null | undefined, inline = false) => renderText(text ?? '', { resolveRef }, inline);
  const param = (p: Json): Param => ({
    name: p.name,
    type: p.type ?? '',
    optional: p.optional,
    variadic: p.variadic,
    doc: md(p.doc, true),
    choices: p.choices?.length ? p.choices : undefined,
  });
  const examples = (list: Json[] | undefined): Example[] => (list ?? []).map((e) => ({ title: e.title, html: codeBlock(e.lua.replace(/\n$/, ''), 'lua') }));
  const code = (text: string) => `<code>${escapeHtml(text)}</code>`;
  const refLink = (id: string | null) => (id && ids.has(id) ? `<a href="${refUrl(id)}" data-ref="${id.slice(4)}"><code>${id.split('/').slice(1).join('/')}</code></a>` : id ? code(id.split('/').slice(1).join('/')) : '');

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
    overloads: [],
    examples: [],
    facts: [],
    see: (e.see ?? []).filter((id: string) => {
      if (!ids.has(id)) warn(`${e.id}: "see" names ${id}, which is not in the reference`);
      return ids.has(id);
    }),
    methods: [],
    definedIn: e.defined_in,
    since: e.since ?? null,
  });

  for (const f of api.functions) {
    const kind = f.id.slice(4).split('/')[0];
    const r = base(f, kind);
    r.sides = f.sides;
    const file = (f.defined_in as string).split('/src/')[1] ?? '';
    r.group = FUNCTION_GROUPS[file.replace(/^resources\//, '')] ?? FUNCTION_GROUPS[file] ?? 'Other';
    r.params = f.params.map(param);
    r.returns = f.returns.map((x: Json) => ({ type: x.type, name: x.name, doc: md(x.doc, true) }));
    r.overloads = f.overloads;
    r.examples = examples(f.examples);
    const args = f.params.map((p: Json) => `${p.name}${p.optional && !p.variadic ? '?' : ''}: ${p.type}`).join(', ');
    const rets = f.returns.map((x: Json) => x.type).join(', ');
    r.signature =
      f.kind === 'variable' ? `${f.name}: ${f.type ?? 'any'}` : f.kind === 'table' ? `${f.name} (a table)` : `${f.name}(${args})${rets ? ` → ${rets}` : ''}`;
    if (f.kind !== 'function') r.facts.push(['Kind', f.kind === 'callable' ? 'A table you can also call' : f.kind === 'method' ? 'Method' : f.kind === 'table' ? 'Table of functions' : 'Value']);
    if (f.since) r.facts.push(['Since', md(f.since, true)]);
    reference.push(r);
  }
  for (const c of api.classes) {
    const r = base(c, 'class');
    r.sides = c.sides;
    r.group = 'Classes';
    r.fields = c.fields.map(param);
    r.methods = c.methods.filter((id: string) => ids.has(id));
    reference.push(r);
  }
  const EVENT_GROUPS: Record<string, string> = { resources: 'Resources hear these', game: 'The server tells games', internal: 'Between games and the server' };
  for (const e of api.events) {
    const r = base(e, 'event');
    r.sides = [e.audience];
    r.group = EVENT_GROUPS[e.audience] ?? e.audience;
    r.params = e.args.map(param);
    r.fields = e.fields.map(param);
    r.signature = `AddEventHandler('${e.name}', function(${e.fields.length ? 'data' : e.args.map((a: Json) => a.name).join(', ')}) end)`;
    if (e.audience === 'resources') r.facts.push(['source', md(e.source, true)]);
    r.facts.push(['Cancellable', e.cancellable ? 'Yes: a handler refuses it with <code>CancelEvent()</code>' : 'No']);
    if (e.since) r.facts.push(['Since', md(e.since, true)]);
    reference.push(r);
  }
  for (const c of api.commands) {
    const r = base(c, 'command');
    r.sides = c.contexts;
    r.status = c.status;
    r.group = c.group ?? 'Other';
    r.signature = c.usage;
    r.params = c.params.map(param);
    r.fields = c.options.map((o: Json) => ({ name: o.name, type: o.value ?? '', doc: md(o.doc, true) }));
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
    if (s.convar) r.facts.push(['Convar', 'Resources read it with <code>GetConvar</code> too']);
    if (s.example) r.examples.push({ title: 'In server.cfg', html: codeBlock(s.example, 'cfg') });
    reference.push(r);
  }
  for (const c of api.convars) {
    const r = base(c, 'convar');
    r.group = 'Convars';
    r.signature = `GetConvar('${c.name}', ${c.default ? `'${c.default}'` : "''"})`;
    r.facts.push(['Type', c.type]);
    if (c.default) r.facts.push(['Default', code(c.default)]);
    if (c.setting) r.facts.push(['Setting', refLink(c.setting)]);
    reference.push(r);
  }
  const MANIFEST_GROUPS: Record<string, string> = { read: 'Read', 'ignored-with-note': 'Ignored, with a warning', ignored: 'Ignored (FiveM keys)' };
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

  const referenceKinds: ReferenceKindInfo[] = KINDS.map((k) => ({
    kind: k.kind,
    title: k.title,
    description: md(k.description, true),
    count: api[k.key].length,
  }));
  for (const k of KINDS) urls.push(`/docs/reference/${k.kind}`);
  urls.push('/docs/reference');

  for (const r of reference) {
    searchDocs.push({ t: r.name, u: refUrl(r.id), k: r.kind, s: plain(r.summary.replace(/<[^>]+>/g, '')), x: plain(r.description.replace(/<[^>]+>/g, ' ')).slice(0, 400) });
  }

  // Natives: a compact index, then each namespace in full.
  const namespaces: string[] = [];
  const confidences: string[] = [];
  const indexOf = (list: string[], v: string) => {
    let i = list.indexOf(v);
    if (i < 0) i = list.push(v) - 1;
    return i;
  };
  const rows: NativesIndex['rows'] = [];
  const byNamespace = new Map<string, Native[]>();
  for (const n of api.natives.entries) {
    const flags = (n.fully_documented ? NATIVE_DOCUMENTED : 0) | (n.refused ? NATIVE_REFUSED : 0) | (n.examples.length ? NATIVE_EXAMPLES : 0);
    const pascal = n.pascal_name && n.pascal_name !== pascalOf(n.name) ? n.pascal_name : '';
    rows.push([n.name, indexOf(namespaces, n.namespace), n.hash.slice(2), indexOf(confidences, n.confidence), flags, pascal, n.aliases.join(' ')]);
    const native: Native = {
      name: n.name,
      namespace: n.namespace,
      hash: n.hash,
      params: n.params,
      returns: n.returns,
      confidence: n.confidence,
      aliases: n.aliases,
      pascal: n.pascal_name,
      refused: n.refused,
      documented: n.fully_documented,
      examples: examples(n.examples),
    };
    if (!byNamespace.has(n.namespace)) byNamespace.set(n.namespace, []);
    byNamespace.get(n.namespace)!.push(native);
    urls.push(`/docs/natives/${n.name}`);
  }
  const index: NativesIndex = { namespaces, confidences, rows };
  put('natives-index.json', index);
  for (const [ns, list] of byNamespace) put(`natives/${ns}.json`, list);
  urls.push('/docs/natives');

  // The game catalog, when scripts/sync-docs.py has copied one in.
  let catalog: CatalogInfo | null = null;
  const catalogDir = join(contentDir, 'catalog');
  if (existsSync(join(catalogDir, 'catalog.json'))) {
    const data: Json = readJson(join(catalogDir, 'catalog.json'));
    const kinds: CatalogKindInfo[] = [];
    for (const kind of CATALOG_KINDS) {
      // Those with a picture first, then those with a display name, then by name.
      const entries: CatalogEntry[] = [...(data[kind] ?? [])].sort(
        (a: CatalogEntry, b: CatalogEntry) =>
          Number(!!b.image) - Number(!!a.image) || Number(!!b.display_name) - Number(!!a.display_name) || (a.name ?? '~').localeCompare(b.name ?? '~'),
      );
      if (!entries.length) continue;
      const file = `catalog/${kind}.json`;
      put(file, entries);
      kinds.push({ kind, title: CATALOG_TITLES[kind]!, count: entries.length, file, images: entries.filter((e) => e.image).length });
      urls.push(`/docs/catalog/${kind}`);
      for (const e of entries) {
        const slug = catalogSlug(e);
        urls.push(`/docs/catalog/${kind}/${slug}`);
        searchDocs.push({
          t: e.display_name || e.name || e.hash,
          u: `/docs/catalog/${kind}/${slug}`,
          k: CATALOG_SINGULAR[kind]!,
          s: [e.display_name ? e.name : null, e.class].filter(Boolean).join(' · '),
          x: [e.hash, e.joaat].filter(Boolean).join(' '),
        });
      }
    }
    let objects: CatalogInfo['objects'] = null;
    const objectsPath = join(catalogDir, 'objects.txt');
    if (existsSync(objectsPath)) {
      const names = readFileSync(objectsPath, 'utf8').split('\n').filter(Boolean);
      const odd: Record<string, [string, string | null]> = existsSync(join(catalogDir, 'objects-keys.json')) ? readJson(join(catalogDir, 'objects-keys.json')) : {};
      const chunks = Math.ceil(names.length / OBJECT_CHUNK);
      for (let i = 0; i < chunks; i++) put(`catalog/objects-names-${i}.json`, names.slice(i * OBJECT_CHUNK, (i + 1) * OBJECT_CHUNK));
      const byKey = new Map<string, Record<string, string>>();
      const byJoaat = new Map<string, Record<string, string>>();
      const add = (map: Map<string, Record<string, string>>, hash: string, name: string) => {
        const prefix = hash.slice(2, 4);
        if (!map.has(prefix)) map.set(prefix, {});
        map.get(prefix)![hash] = name;
      };
      for (const name of names) {
        add(byKey, odd[name]?.[0] ?? modelKey(name), name);
        add(byJoaat, odd[name]?.[1] ?? joaat(name), name);
      }
      for (const [prefix, map] of byKey) put(`catalog/objects-key-${prefix}.json`, map);
      for (const [prefix, map] of byJoaat) put(`catalog/objects-joaat-${prefix}.json`, map);
      objects = { count: names.length, chunks };
      urls.push('/docs/catalog/objects');
    }
    catalog = { gameBuild: data.game_build ?? '', kinds, objects };
  }
  urls.push('/docs/catalog');
  put('search.json', searchDocs);

  return {
    manifest: {
      home,
      audiences,
      extra,
      referenceKinds,
      natives: {
        count: api.natives.count,
        callable: api.natives.callable,
        documented: api.natives.fully_documented,
        gameBuild: api.game_build,
        rule: md(api.natives.fully_documented_rule, true),
      },
      catalog,
      source: { commit: source.commit ?? null, date: source.commit_date ?? null },
    },
    files,
    urls,
    warnings,
  };
}
