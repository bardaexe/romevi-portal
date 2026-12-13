// @vitest-environment node
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { encodeName, frontMatter, generate, guidePath, pascalOf, refUrl } from './generate';
import { renderGuide, slugify } from './markdown';
import { joaat, modelKey } from '../src/docs/hashes';
import type { GuideData, NativesIndex, RefEntry, SearchDoc } from '../src/docs/types';

const content = fileURLToPath(new URL('../content', import.meta.url));
const pages = fileURLToPath(new URL('../docs-pages', import.meta.url));

describe('addresses', () => {
  it('maps ids and files to the site', () => {
    expect(refUrl('ref:function/Citizen.Wait')).toBe('/docs/reference/function/Citizen.Wait');
    expect(refUrl('ref:event/romevi:playerDied')).toBe('/docs/reference/event/romevi:playerDied');
    expect(refUrl('ref:native/SET_ENTITY_HEALTH')).toBe('/docs/natives/SET_ENTITY_HEALTH');
    expect(encodeName('identifier.<kind>')).toBe('identifier.%3Ckind%3E');
    expect(guidePath('owners/install.md')).toBe('owners/install');
    expect(guidePath('owners/index.md')).toBe('owners');
    expect(guidePath('index.md')).toBe('');
    expect(pascalOf('_GET_PED_IN_TRANSPORT_SEAT')).toBe('GetPedInTransportSeat');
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
  it('match the game\u2019s', () => {
    // The catalog README's example, and a name longer than one 16-byte block.
    expect(modelKey('airbus')).toBe('0xEEBAE6AD3830E800');
    expect(joaat('airbus')).toBe('0x4C80EB0E');
    expect(modelKey('AIRBUS')).toBe('0xEEBAE6AD3830E800');
    expect(modelKey('nm_33d_slod_children_am_fakeint_business_02_5m_lod_cln')).toBe('0x00113DDD5CAD8D6A');
  });
});

describe('guides', () => {
  const ctx = {
    file: 'developers/natives.md',
    resolveRef: (id: string) => (id === 'ref:function/InvokeNative' ? '/docs/reference/function/InvokeNative' : undefined),
    guideUrl: (f: string) => (f === 'owners/server-cfg.md' ? '/docs/owners/server-cfg' : undefined),
    warn: () => {},
  };

  it('rewrites links, anchors headings and wraps code', () => {
    const page = renderGuide(
      '# Title\n\nSee [`InvokeNative`](ref:function/InvokeNative), [gone](ref:function/Nope) and [population](../owners/server-cfg.md#population).\n\n## Two words\n\n```lua\nprint(1)\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n',
      ctx,
    );
    expect(page.title).toBe('Title');
    expect(page.html).not.toContain('<h1');
    expect(page.html).toContain('href="/docs/reference/function/InvokeNative"');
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

  it('resolves the guides’ links, but for those the reference lacks', () => {
    // Every warning is a link the source has wrong; the site renders it as plain text.
    for (const w of out.warnings) expect(w).toMatch(/is not in the reference|no such heading/);
    const natives = json<GuideData>('guide/developers/natives.json');
    expect(natives.html).toContain('href="/docs/natives/GET_ENTITY_COORDS"');
  });

  it('turns the reference into pages', () => {
    const reference = json<RefEntry[]>('reference.json');
    const spawn = reference.find((r) => r.id === 'ref:function/AddDoorToSystem')!;
    expect(spawn.signature).toMatch(/^AddDoorToSystem\(doorHash: integer/);
    expect(spawn.examples[0]!.html).toContain('language-lua');
    expect(reference.find((r) => r.id === 'ref:setting/accounts_database')!.status).toBe('refused');
    expect(out.manifest.referenceKinds.reduce((n, k) => n + k.count, 0)).toBe(reference.length);
  });

  it('indexes the natives compactly and splits them by namespace', () => {
    const index = json<NativesIndex>('natives-index.json');
    expect(index.rows.length).toBe(out.manifest.natives.count);
    for (const ns of index.namespaces) expect(out.files.has(`natives/${ns}.json`), ns).toBe(true);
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

  it('builds a search index without natives', () => {
    const search = json<SearchDoc[]>('search.json');
    expect(search.some((d) => d.k === 'section' && d.u.includes('#'))).toBe(true);
    expect(search.some((d) => d.k === 'function')).toBe(true);
    expect(search.some((d) => d.k === 'native')).toBe(false);
  });
});
