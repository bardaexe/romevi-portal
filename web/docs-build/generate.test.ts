// @vitest-environment node
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { encodeName, frontMatter, generate, guidePath, REPOSITORY_PATH, refUrl } from './generate';
import { renderGuide, slugify } from './markdown';
import { joaat, modelKey } from '../src/docs/hashes';
import { memberOf, nativeName, refLabel } from '../src/docs/names';
import type { ClassPage, GuideData, Native, NativesIndex, RefEntry, SearchDoc } from '../src/docs/types';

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
      if (name === 'guide/developers/porting.json' || name === 'search.json' || name.startsWith('catalog/')) continue;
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

  it('splits the catalog, objects by name and by key', () => {
    const catalog = out.manifest.catalog;
    if (!catalog) return; // No catalog synced yet: the pages say it is coming.
    for (const k of catalog.kinds) expect(out.files.has(k.file), k.file).toBe(true);
    if (catalog.objects) {
      expect(out.files.has('catalog/objects-names-0.json')).toBe(true);
      const names = JSON.parse(out.files.get('catalog/objects-names-0.json')!) as string[];
      const key = modelKey(names[0]!);
      const keys = JSON.parse(out.files.get(`catalog/objects-key-${key.slice(2, 4)}.json`)!) as Record<string, string>;
      expect(keys[key]).toBe(names[0]);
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
});
