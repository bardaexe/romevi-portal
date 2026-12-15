// @vitest-environment node
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { catalogRow, encodeName, frontMatter, generate, generateCatalog, guidePath, readCatalogDetails, REPOSITORY_PATH, refUrl } from './generate';
import { renderGuide, slugify } from './markdown';
import { build, groupHash } from './plugin';
import { CATALOG_ONE_FILE, catalogShard } from '../src/docs/catalog-kinds';
import { joaat, modelKey } from '../src/docs/hashes';
import { memberOf, nativeName, refLabel } from '../src/docs/names';
import type { CatalogEntry, CatalogPageFile, CatalogRow, CatalogWardrobe, ClassPage, GuideData, Native, NativesIndex, RefEntry, SearchDoc } from '../src/docs/types';

const content = fileURLToPath(new URL('../content', import.meta.url));
const pages = fileURLToPath(new URL('../docs-pages', import.meta.url));

describe('addresses', () => {
  it('maps ids and files to the site', () => {
    expect(refUrl('ref:class/Player')).toBe('/docs/reference/class/Player');
    expect(refUrl('ref:method/Player:GetHealth')).toBe('/docs/reference/class/Player#method-GetHealth');
    expect(refUrl('ref:function/Vehicle.Create')).toBe('/docs/reference/class/Vehicle#function-Create');
    expect(refUrl('ref:hook/Player.OnDied')).toBe('/docs/reference/class/Player#hook-OnDied');
    expect(refUrl('ref:property/Player.Name')).toBe('/docs/reference/class/Player#property-Name');
    expect(refUrl('ref:function/Nui.Send@ingame')).toBe('/docs/reference/class/Nui#function-Send-ingame');
    expect(refUrl('ref:page/call')).toBe('/docs/reference/class/Nui#page-call');
    expect(refUrl('ref:shape/PlayerHit')).toBe('/docs/reference/shape/PlayerHit');
    expect(refUrl('ref:event/romevi:playerDied')).toBe('/docs/reference/event/romevi:playerDied');
    expect(refUrl('ref:native/SET_ENTITY_HEALTH')).toBe('/docs/natives/SET_ENTITY_HEALTH');
    expect(refUrl('ref:principal/group.<name>')).toBe('/docs/reference/principal/group.%3Cname%3E');
    expect(encodeName('identifier.<kind>')).toBe('identifier.%3Ckind%3E');
    expect(memberOf('ref:method/Player:GetHealth')).toEqual({ kind: 'method', className: 'Player', name: 'GetHealth', side: null });
    expect(memberOf('ref:class/Player')).toBeUndefined();
    expect(refLabel('ref:function/Nui.Send@ingame')).toBe('Nui.Send');
    expect(refLabel('ref:page/call')).toBe('Nui.call');
    expect(nativeName('player.Native.Await.Entity.GET_ENTITY_HEALTH(player)')).toBe('GET_ENTITY_HEALTH');
    expect(guidePath('owners/install.md')).toBe('owners/install');
    expect(guidePath('owners/index.md')).toBe('owners');
    expect(guidePath('index.md')).toBe('');
  });

  it('makes GitHub heading ids', () => {
    expect(slugify('6. Let a resource stop and start other resources')).toBe('6-let-a-resource-stop-and-start-other-resources');
    expect(slugify('Numbers, memory and why some calls are refused')).toBe('numbers-memory-and-why-some-calls-are-refused');
    expect(slugify('The `ensure` line')).toBe('the-ensure-line');
  });

  it('reads front matter', () => {
    const { meta, body } = frontMatter('---\ntitle: A: b\norder: 3\naudience: owners\n---\n# A\n');
    expect(meta).toMatchObject({ title: 'A: b', order: 3, audience: 'owners' });
    expect(body).toBe('# A\n');
  });
});

describe('hashes', () => {
  it('match the game’s', () => {
    // The catalog's own example, and a name longer than one 16-byte block.
    expect(modelKey('airbus')).toBe('0xEEBAE6AD3830E800');
    expect(joaat('airbus')).toBe('0x4C80EB0E');
    expect(modelKey('AIRBUS')).toBe('0xEEBAE6AD3830E800');
    expect(modelKey('nm_33d_slod_children_am_fakeint_business_02_5m_lod_cln')).toBe('0x00113DDD5CAD8D6A');
  });
});

describe('guides', () => {
  const ctx = {
    file: 'developers/natives.md',
    resolveRef: (id: string) => (id === 'ref:method/Player:GetHealth' || id === 'ref:principal/group.<name>' ? refUrl(id) : undefined),
    guideUrl: (f: string) => (f === 'owners/server-cfg.md' ? '/docs/owners/server-cfg' : undefined),
    warn: () => {},
  };

  it('rewrites links, anchors headings and wraps code', () => {
    const page = renderGuide(
      '# Title\n\nSee [`player:GetHealth`](ref:method/Player:GetHealth), [groups](ref:principal/group.<name>), [gone](ref:function/Nope) and [population](../owners/server-cfg.md#population).\n\n## Two words\n\n```lua\nprint(1)\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n',
      ctx,
    );
    expect(page.title).toBe('Title');
    expect(page.html).not.toContain('<h1');
    expect(page.html).toContain('href="/docs/reference/class/Player#method-GetHealth"');
    expect(page.html).toContain('href="/docs/reference/principal/group.%3Cname%3E"');
    expect(page.html).toContain('<span class="doc-dead-link" title="Not in the reference yet">gone</span>');
    expect(page.html).toContain('href="/docs/owners/server-cfg#population"');
    expect(page.html).toContain('<h2 id="two-words">');
    expect(page.html).toContain('class="doc-copy"');
    expect(page.html).toContain('hljs language-lua');
    expect(page.html).toContain('<div class="doc-table"><table>');
    expect(page.headings).toEqual([{ id: 'two-words', text: 'Two words', level: 2 }]);
  });
});

describe('the synced content', () => {
  const out = generate(content, pages);
  const json = <T,>(name: string): T => JSON.parse(out.files.get(name)!) as T;

  it('reads the reference of schema version 2', () => {
    const api = JSON.parse(readFileSync(`${content}/romevi-api.json`, 'utf8'));
    expect(api.schema_version).toBe(2);
  });

  it('has every guide of the sidebar, in its order', () => {
    expect(out.manifest.home.url).toBe('/docs');
    expect(out.manifest.audiences.map((a) => a.id)).toEqual(['owners', 'developers', 'players']);
    for (const a of out.manifest.audiences) {
      for (const s of a.sections) for (const p of s.pages) expect(out.files.has(p.file), p.file).toBe(true);
    }
    const install = json<GuideData>('guide/owners/install.json');
    expect(install.html.length).toBeGreaterThan(1000);
    expect(install.headings.length).toBeGreaterThan(2);
  });

  it('resolves every link of the guides', () => {
    // A warning is a link the source has wrong; the site would render it as plain text.
    expect(out.warnings).toEqual([]);
    const natives = json<GuideData>('guide/developers/natives.json');
    expect(natives.html).toContain('href="/docs/natives/');
    expect(natives.html).toContain('href="/docs/reference/class/');
  });

  it('makes a page per class with every member, its tables and what it inherits', () => {
    expect(out.manifest.classes.length).toBe(out.manifest.referenceKinds.find((k) => k.kind === 'class')!.count);
    for (const c of out.manifest.classes) expect(out.files.has(c.file), c.file).toBe(true);
    const player = json<ClassPage>('class/Player.json');
    const health = player.methods.find((m) => m.name === 'GetHealth')!;
    expect(health.anchor).toBe('method-GetHealth');
    expect(health.signature).toMatch(/^player:GetHealth\(\) → number/);
    expect(health.examples[0]!.html).toContain('language-lua');
    const died = player.hooks.find((m) => m.name === 'OnDied')!;
    expect(died.signature).toBe('Player.OnDied(function(player, death) end)');
    expect(died.args.map((a) => a.name)).toEqual(['player', 'death']);
    expect(player.functions.find((m) => m.name === 'Get')!.signature).toBe('Player.Get(id: integer) → Player?');
    expect(player.properties.find((m) => m.name === 'Name')!.signature).toBe('player.Name: string');
    expect(player.shapes.map((s) => s.name)).toContain('PlayerHit');
    // Types link to their classes and tables.
    expect(died.args[1]!.type).toContain('href="/docs/reference/shape/');
    // Every member's examples come through, as many as the reference has.
    const api = JSON.parse(readFileSync(`${content}/romevi-api.json`, 'utf8'));
    for (const c of api.classes) {
      const page = json<ClassPage>(`class/${c.name}.json`);
      const shown = new Map([...page.properties, ...page.functions, ...page.methods, ...page.hooks].map((m) => [m.id, m.examples.length]));
      for (const key of ['properties', 'functions', 'methods', 'hooks']) for (const m of c[key]) expect(shown.get(m.id), m.id).toBe(m.examples.length);
      expect(page.examples.length, c.id).toBe(c.examples.length);
    }

    const vehicle = json<ClassPage>('class/Vehicle.json');
    expect(vehicle.extends).toEqual(['Entity']);
    expect(vehicle.inherited[0]!.members.some((m) => m.id === 'ref:method/Entity:GetPosition')).toBe(true);
    expect(json<ClassPage>('class/Pickup.json').extends).toEqual(['Object', 'Entity']);

    // The page's object is on the Nui group's page, its examples with the page's JavaScript.
    const nui = json<ClassPage>('class/Nui.json');
    expect(nui.page.map((m) => m.anchor)).toContain('page-call');
    expect(nui.functions.some((m) => m.anchor === 'function-Send-ingame')).toBe(true);
    expect(nui.hooks.find((m) => m.name === 'OnCallback')!.examples[0]!.page).toContain('language-javascript');

    const vector = json<ClassPage>('class/Vector3.json');
    expect(vector.call!.signature).toBe('Vector3(x: number, y: number, z: number) → Vector3');
    expect(vector.operators.map((o) => o.symbol)).toContain('+');
  });

  it('turns the other entries into pages', () => {
    const reference = json<RefEntry[]>('reference.json');
    const kinds = new Set(reference.map((r) => r.kind));
    for (const k of ['shape', 'reason', 'global', 'event', 'command', 'setting', 'convar', 'manifest', 'ace', 'principal']) expect(kinds.has(k), k).toBe(true);
    expect(kinds.has('function')).toBe(false);
    expect(reference.find((r) => r.id === 'ref:setting/accounts_database')!.status).toBe('refused');
    const hit = reference.find((r) => r.id === 'ref:shape/PlayerHit')!;
    expect(hit.fields.length).toBeGreaterThan(0);
    expect(hit.facts.find(([k]) => k === 'Used by')![1]).toContain('#hook-OnDamaged');
    const dead = reference.find((r) => r.id === 'ref:reason/dead')!;
    expect(dead.facts.find(([k]) => k === 'Given by')![1]).toContain('/docs/reference/class/');
    expect(out.manifest.referenceKinds.filter((k) => k.kind !== 'class').reduce((n, k) => n + k.count, 0)).toBe(reference.length);
  });

  it('shows no file of a repository and names no other platform', () => {
    expect(REPOSITORY_PATH.test('see docs/HOSTING.md')).toBe(true);
    expect(REPOSITORY_PATH.test('read the README')).toBe(true);
    expect(REPOSITORY_PATH.test('the player.api.toml file')).toBe(true);
    expect(REPOSITORY_PATH.test('a player.Name and a Vector3')).toBe(false);
    const platforms = /\b(?:fivem|redm|cfx\.re|citizenfx|alt:v|rage ?mp)\b/i;
    // The porting page is the one that names another platform, and search finds it by its words.
    const porting = (d: SearchDoc) => d.u.startsWith('/docs/developers/porting');
    for (const d of json<SearchDoc[]>('search.json').filter((x) => !porting(x))) expect(platforms.exec(JSON.stringify(d))?.[0], d.u).toBeUndefined();
    for (const [name, data] of out.files) {
      if (name === 'guide/developers/porting.json' || name === 'search.json') continue;
      // The reference's descriptions and the pages; no file the site serves says where in a repository it came from.
      expect(platforms.exec(data)?.[0], name).toBeUndefined();
      if (name.startsWith('class/') || name === 'reference.json' || name.startsWith('natives/')) {
        expect(data, name).not.toMatch(/defined_in|docs_page|\.api\.toml/);
      }
    }
  });

  it('gives each native its domain and examples', () => {
    const index = json<NativesIndex>('natives-index.json');
    expect(index.rows.length).toBe(out.manifest.natives.count);
    expect(index.domains).toContain('Entity');
    expect(out.manifest.natives.domains).toBe(index.domains.length);
    for (const d of index.domains) expect(out.files.has(`natives/${d}.json`), d).toBe(true);
    const health = json<Native[]>('natives/Entity.json').find((n) => n.name === 'GET_ENTITY_HEALTH')!;
    expect(health.domain).toBe('Entity');
    expect(health.examples[0]!.html).toContain('Native');
    // The index stays small: what the list needs, no more.
    expect(out.files.get('natives-index.json')!.length).toBeLessThan(700_000);
  });

  it('pages every kind of the catalog in a group of files', () => {
    const catalog = out.manifest.catalog;
    if (!catalog) return; // No catalog synced yet: the pages say it is coming.
    const data = JSON.parse(readFileSync(`${content}/catalog/catalog.json`, 'utf8'));
    for (const k of catalog.kinds) {
      const group = out.groups.get(k.group)!;
      expect(group, k.kind).toBeDefined();
      expect(k.pages).toBe(Math.ceil(k.count / k.pageSize));
      const pages = Array.from({ length: k.pages }, (_, i) => (JSON.parse(group.get(`p/${i + 1}.json`)!) as CatalogPageFile).items);
      // Full pages, the last one the rest; nothing past it.
      for (const items of pages.slice(0, -1)) expect(items.length, k.kind).toBe(k.pageSize);
      expect(pages.at(-1)!.length).toBe(k.count - (k.pages - 1) * k.pageSize);
      expect(group.has(`p/${k.pages + 1}.json`)).toBe(false);
      // Every entry on exactly one page, in the data's order.
      const listed = pages.flat().map((r) => (typeof r === 'string' ? r : (r.name ?? r.hash)));
      expect(new Set(listed).size, k.kind).toBe(k.count);
      if (k.entries === 'none') continue;
      const entries = data[k.kind] as CatalogEntry[];
      expect(listed).toEqual(entries.map((e) => e.name ?? e.hash));
      // …and in exactly one shard, the one its slug's JOAAT names.
      const sharded = new Map<string, string>();
      for (const [path, json] of group) {
        if (!path.startsWith('e/')) continue;
        for (const e of JSON.parse(json) as CatalogEntry[]) {
          const slug = e.name ?? e.hash;
          expect(sharded.has(slug), slug).toBe(false);
          sharded.set(slug, path);
        }
      }
      expect(sharded.size).toBe(k.count);
      for (const [slug, path] of sharded) expect(path).toBe(`e/${catalogShard(k.count, joaat(slug))}.json`);
      expect(k.entries).toBe(k.count < CATALOG_ONE_FILE ? 'all' : 'shards');
      // The rows are the slim list form: no stats.
      const first = pages[0]![0] as CatalogRow;
      expect(first).toEqual(catalogRow(entries[0]!));
      expect('stats' in first).toBe(false);
      // Pictured first, then those with a display name, then by name; clothing and the blip and
      // marker kinds but the icons by name alone, those known by their key only last
      // (scripts/sync-docs.py's order).
      const byName = ['clothing', 'blip_styles', 'blip_modifiers', 'blip_colors', 'marker_types', 'marker_colors'].includes(k.kind);
      const rank = (e: CatalogEntry) => (byName ? 0 : (e.image ? 0 : 2) + (e.display_name ? 0 : 1));
      for (let i = 1; i < entries.length; i++) {
        const [a, b] = [entries[i - 1]!, entries[i]!];
        expect(rank(a) < rank(b) || (rank(a) === rank(b) && (a.name ?? '~') <= (b.name ?? '~')), `${k.kind}: ${a.name} before ${b.name}`).toBe(true);
      }
      expect(k.named).toBe(entries.filter((e) => e.name).length);
    }
    const peds = catalog.kinds.find((k) => k.kind === 'peds');
    if (peds) {
      expect(peds.pageSize).toBe(60);
      expect(peds.classes.reduce((n, c) => n + c.count, 0)).toBeLessThanOrEqual(peds.count);
      // The wardrobes: in full in the entry shards, every piece an outfit names in its list, the
      // counts the pages show taken from them; catalog.json keeps a summary of each.
      const wardrobes = [...out.groups.get(peds.group)!]
        .filter(([path]) => path.startsWith('e/'))
        .flatMap(([, json]) => JSON.parse(json) as CatalogEntry[])
        .map((e) => e.wardrobe)
        .filter((w): w is CatalogWardrobe => !!w);
      if (wardrobes.length) {
        expect(peds.wardrobes).toEqual({
          peds: wardrobes.length,
          outfits: wardrobes.reduce((n, w) => n + w.outfits.length, 0),
          named: wardrobes.reduce((n, w) => n + w.outfits.filter((o) => o[1]).length, 0),
          pieces: wardrobes.reduce((n, w) => n + w.outfits.reduce((m, o) => m + o[5].length, 0), 0),
        });
        for (const w of wardrobes) {
          for (const o of w.outfits) {
            expect(o[0]).toMatch(/^0x[0-9A-F]{8}$/);
            if (o[1]) expect(joaat(o[1])).toBe(o[0]);
            for (const i of o[5]) expect(w.pieces[i]).toBeDefined();
          }
        }
        const summaries = (data.peds as { wardrobe?: { outfits: number; names: string[] } }[]).filter((e) => e.wardrobe);
        expect(summaries.length).toBe(wardrobes.length);
        expect(summaries.every((s) => typeof s.wardrobe!.outfits === 'number' && s.wardrobe!.names.length === s.wardrobe!.outfits)).toBe(true);
      }
    }
    const objects = catalog.kinds.find((k) => k.kind === 'objects');
    if (objects) {
      expect(objects).toMatchObject({ rows: 'names', pageSize: 100, entries: 'none' });
      const group = out.groups.get(objects.group)!;
      const name = (JSON.parse(group.get('p/1.json')!) as CatalogPageFile).items[0] as string;
      // Keys look up their names in their prefix's file.
      const key = modelKey(name);
      expect((JSON.parse(group.get(`k/${key.slice(2, 4).toLowerCase()}.json`)!) as Record<string, string>)[key]).toBe(name);
      const hash = joaat(name);
      expect((JSON.parse(group.get(`j/${hash.slice(2, 4).toLowerCase()}.json`)!) as Record<string, string>)[hash]).toBe(name);
      // Every prefix has its file, so none is answered with the site's page.
      for (let i = 0; i < 256; i++) expect(group.has(`k/${i.toString(16).padStart(2, '0')}.json`)).toBe(true);
    }
  });

  it('builds a search index of guides, classes and members, without natives', () => {
    const search = json<SearchDoc[]>('search.json');
    expect(search.some((d) => d.k === 'section' && d.u.includes('#'))).toBe(true);
    expect(search.find((d) => d.t === 'Player:GetHealth')).toMatchObject({ k: 'method', n: 'GetHealth', u: '/docs/reference/class/Player#method-GetHealth' });
    expect(search.find((d) => d.t === 'Player')).toMatchObject({ k: 'class', u: '/docs/reference/class/Player' });
    expect(search.find((d) => d.t === 'Nui.call')).toMatchObject({ k: 'page' });
    expect(search.some((d) => d.k === 'native')).toBe(false);
  });

  it('puts one address per kind in the manifest, none per file', () => {
    if (!out.manifest.catalog) return;
    expect([...out.files.keys()].filter((f) => f.startsWith('catalog'))).toEqual([]);
    const built = build(out);
    expect(Object.keys(built.groups).sort()).toEqual(out.manifest.catalog.kinds.map((k) => k.group).sort());
    for (const k of out.manifest.catalog.kinds) {
      const base = built.groups[k.group]!;
      expect(base).toMatch(new RegExp(`^/docs-data/catalog-${k.kind}\\.[0-9a-f]{10}$`));
      expect(built.served.has(`${base}/p/1.json`)).toBe(true);
      expect(built.served.has(`${base}/p/${k.pages}.json`)).toBe(true);
    }
    expect(Object.values(built.addresses).some((a) => a.includes('catalog'))).toBe(false);
  });
});

describe('a kind with details', () => {
  const dir = mkdtempSync(join(tmpdir(), 'romevi-details-'));
  const wardrobe: CatalogWardrobe = {
    items: 9,
    outfits: [
      ['0x31979DC0', 'outfit_00', 1, 0.973, 'tshirtpolo · pantscargo', [0, 1]],
      ['0x459CAB43', null, 0, null, null, [1, 2]],
    ],
    pieces: [['0x00000010', 'tshirts', 'tshirtpolo', null, 'garment_a'], ['0x00000011', '0x00001234'], ['0x00000012', 'pants', 'pantscargo', '0x00000077']],
  };
  const summary = { items: 9, outfits: 2, picked: 1, names: ['outfit_00', '0x459CAB43'] };
  writeFileSync(
    join(dir, 'catalog.json'),
    JSON.stringify({
      game_build: 'test',
      peds: [
        { name: 'g_m_y_guard_00', hash: '0x000000000000000C', joaat: '0x000000C0', wardrobe: summary },
        { name: null, hash: '0x000000000000000D', joaat: '0x000000D0', wardrobe: summary },
        { name: 'a_m_y_plain_00', hash: '0x000000000000000E', joaat: '0x000000E0' },
      ],
    }),
  );
  writeFileSync(join(dir, 'peds-details.jsonl'), [{ slug: 'g_m_y_guard_00', wardrobe }, { slug: '0x000000000000000D', wardrobe: { ...wardrobe, outfits: wardrobe.outfits.slice(0, 1) } }].map((l) => JSON.stringify(l)).join('\n') + '\n');
  const { catalog, groups } = generateCatalog(dir, [], []);
  const group = groups.get('catalog-peds')!;
  const entries = JSON.parse(group.get('e/all.json')!) as CatalogEntry[];

  it('gives the entry pages the details in place of their summaries', () => {
    expect(readCatalogDetails(dir, 'peds').size).toBe(2);
    expect(entries[0]!.wardrobe).toEqual(wardrobe);
    expect(entries[1]!.wardrobe!.outfits).toHaveLength(1);
    expect('wardrobe' in entries[2]!).toBe(false);
  });

  it('keeps the lists slim and counts the wardrobes for the pages', () => {
    const rows = (JSON.parse(group.get('p/1.json')!) as CatalogPageFile).items as CatalogRow[];
    expect(rows.some((r) => 'wardrobe' in r)).toBe(false);
    expect(catalog!.kinds[0]!.wardrobes).toEqual({ peds: 2, outfits: 3, named: 2, pieces: 6 });
    rmSync(dir, { recursive: true, force: true });
  });
});

describe('a catalog of any kind', () => {
  const dir = mkdtempSync(join(tmpdir(), 'romevi-catalog-'));
  const entry = (name: string, extra: Partial<CatalogEntry> = {}): CatalogEntry => ({ name, hash: joaat(name), ...extra });
  const blips = Array.from({ length: 130 }, (_, i) => entry(`blip_test_${String(i).padStart(3, '0')}`, { class: i % 3 ? 'ambient' : 'activity', image: `/catalog/blips/${i}.webp`, ...(i === 0 ? { swatch: 'ff74a6ff', links: { Colour: 'blip_colors/COLOR_OBJECTIVE' } } : {}) }));
  const clothing = [
    ...Array.from({ length: 101 }, (_, i) => entry(`garment_s01_hat_${i % 2 ? 'mr1' : 'fr1'}_${String(i).padStart(3, '0')}_001`, { character: i % 2 ? 'Jason' : 'Lucia', class: 'Headwear' })),
    { name: null, hash: '0x05A365A9', display_name: 'Unnamed hats 0x05A365A9', character: 'Unknown', class: 'Headwear' },
  ];
  const names = Array.from({ length: 250 }, (_, i) => `prop_test_${String(i).padStart(3, '0')}`);
  const write = (catalog: object) => {
    writeFileSync(join(dir, 'catalog.json'), JSON.stringify(catalog));
    writeFileSync(join(dir, 'objects.txt'), names.join('\n') + '\n');
    writeFileSync(join(dir, 'widgets.txt'), 'widget_a\nwidget_b\n');
  };
  write({ game_build: 'test', blip_icons: blips, clothing, gizmos: [entry('gizmo_a')] });
  const urls: string[] = [];
  const search: SearchDoc[] = [];
  const { catalog, groups } = generateCatalog(dir, urls, search);

  it('takes every list and names file, the known kinds in their order', () => {
    expect(catalog!.kinds.map((k) => k.kind)).toEqual(['clothing', 'objects', 'blip_icons', 'gizmos', 'widgets']);
    const blipKind = catalog!.kinds.find((k) => k.kind === 'blip_icons')!;
    expect(blipKind).toMatchObject({ title: 'Blip icons', picture: 'glyph', section: 'blips', rows: 'cards', count: 130, pages: 3, images: 130, entries: 'all' });
    expect(blipKind.classes).toEqual([
      { value: 'ambient', count: 86 },
      { value: 'activity', count: 44 },
    ]);
    // A kind nothing describes gets the defaults.
    expect(catalog!.kinds.find((k) => k.kind === 'gizmos')).toMatchObject({ title: 'Gizmos', singular: 'gizmo', rows: 'cards', pageSize: 60, pages: 1 });
    expect(catalog!.kinds.find((k) => k.kind === 'widgets')).toMatchObject({ rows: 'names', pageSize: 100, pages: 1, entries: 'none' });
  });

  it('pages them: full pages, then the rest', () => {
    const page = (kind: string, n: number) => (JSON.parse(groups.get(`catalog-${kind}`)!.get(`p/${n}.json`)!) as CatalogPageFile).items;
    expect([page('blip_icons', 1).length, page('blip_icons', 2).length, page('blip_icons', 3).length]).toEqual([60, 60, 10]);
    // A row carries a colour, not the links (those are the entry's page's).
    expect(page('blip_icons', 1)[0]).toEqual({ name: 'blip_test_000', hash: joaat('blip_test_000'), class: 'activity', image: '/catalog/blips/0.webp', swatch: 'ff74a6ff' });
    expect([page('clothing', 1).length, page('clothing', 2).length]).toEqual([100, 2]);
    expect(page('clothing', 2).at(-1)).toMatchObject({ name: null, hash: '0x05A365A9' });
    expect([page('objects', 1).length, page('objects', 2).length, page('objects', 3).length]).toEqual([100, 100, 50]);
    expect(page('objects', 3).at(-1)).toBe('prop_test_249');
  });

  it('lists clothing as rows, counts its characters for its second filter, and leaves it out of search', () => {
    const kind = catalog!.kinds.find((k) => k.kind === 'clothing')!;
    expect(kind).toMatchObject({ rows: 'names', pageSize: 100, pages: 2, count: 102, named: 101, entries: 'all' });
    expect(kind.characters).toEqual([
      { value: 'Lucia', count: 51 },
      { value: 'Jason', count: 50 },
      { value: 'Unknown', count: 1 },
    ]);
    expect((JSON.parse(groups.get('catalog-clothing')!.get('p/1.json')!) as CatalogPageFile).items[0]).toMatchObject({ character: 'Lucia' });
    expect(search).toEqual([]);
    expect(urls).toContain('/docs/catalog/clothing');
    expect(urls.some((u) => u.startsWith('/docs/catalog/clothing/'))).toBe(false);
  });

  it('changes a group’s hash when one entry changes, and only that group’s', () => {
    const before = new Map([...groups].map(([name, files]) => [name, groupHash(files)]));
    write({ game_build: 'test', blip_icons: blips.map((b, i) => (i === 129 ? { ...b, class: 'emoji' } : b)), clothing, gizmos: [entry('gizmo_a')] });
    const after = generateCatalog(dir, [], []).groups;
    expect(groupHash(after.get('catalog-blip_icons')!)).not.toBe(before.get('catalog-blip_icons'));
    expect(groupHash(after.get('catalog-clothing')!)).toBe(before.get('catalog-clothing'));
    expect(groupHash(after.get('catalog-objects')!)).toBe(before.get('catalog-objects'));
    rmSync(dir, { recursive: true, force: true });
  });
});
