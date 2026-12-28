// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// A server's page as HTML (api/server-page.ts), with a stand-in website and API.
import { afterEach, describe, expect, it, vi } from 'vitest';
import shell from '../../index.html?raw';
import { GET, serverHead, shortened } from '../../api/server-page';

const ID = '01a2b80c-7338-73fa-8a70-55ec6801fe9c';
const server = {
  id: ID,
  name: 'Vice <script>alert(1)</script> $& Nights',
  description: 'Roleplay "by" the beach.',
  owner: 'Dor',
  address: '203.0.113.5',
  icon_url: null,
  banner_url: `/api/v1/public/servers/${ID}/pictures/banner/abc`,
};

function answer(status: number, body: unknown = {}) {
  vi.stubGlobal('fetch', (input: string | URL) => Promise.resolve(String(input).endsWith('/index.html') ? new Response(shell) : Response.json(body, { status })));
}
const ask = (id: string) => GET(new Request(`https://portal.romevi.net/api/server-page?id=${id}`));

afterEach(() => vi.unstubAllGlobals());

describe("a server's page as HTML", () => {
  it('names the server, escaped, and neither its owner nor its address', async () => {
    answer(200, server);
    const response = await ask(ID);
    const html = await response.text();
    expect(response.status).toBe(200);
    expect(html).toContain('<title>Vice &lt;script&gt;alert(1)&lt;/script&gt; $&amp; Nights · ROME VI</title>');
    expect(html).toContain('content="Roleplay &quot;by&quot; the beach."');
    expect(html).toContain(`content="https://portal.romevi.net${server.banner_url}"`);
    expect(html).toContain('<div id="root"></div>');
    expect(html).not.toContain('<script>alert');
    expect(html).not.toContain('Dor');
    expect(html).not.toContain('203.0.113.5');
    expect(html).not.toContain('noindex');
  });

  it('answers 404 for a server that is not listed, and for what is no id', async () => {
    answer(404);
    expect((await ask(ID)).status).toBe(404);
    const response = await ask('../../admin');
    expect(response.status).toBe(404);
    expect(await response.text()).toContain('noindex');
  });

  it('keeps nothing while the API is away', async () => {
    answer(500);
    const response = await ask(ID);
    expect(response.status).toBe(503);
    expect(response.headers.get('cache-control')).toBe('no-store');
  });

  it('a page that says nothing stays out of search results', () => {
    expect(serverHead({ ...server, description: ' ' }).hidden).toBe(true);
  });

  it('cuts a long description at a word', () => {
    const cut = shortened('word '.repeat(80));
    expect(cut.length).toBeLessThanOrEqual(160);
    expect(cut.endsWith('word…')).toBe(true);
  });
});
