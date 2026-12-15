/*
 * The docs' data as part of the Vite build. `virtual:docs` is the manifest (sidebar, the data
 * files' and groups' addresses); the data files are written to /docs-data/<name>.<hash>.json
 * and a group's files to /docs-data/<group>.<hash>/<path> (one hash for the whole group, so the
 * manifest carries one address per group), each cached for good, plus /sitemap.xml and
 * /robots.txt. In development they are served from memory and made again when web/content or
 * web/docs-pages change.
 */
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import type { Plugin, ViteDevServer } from 'vite';
import { generate, SITE, type Generated } from './generate.ts';

const VIRTUAL = 'virtual:docs';
const RESOLVED = `\0${VIRTUAL}`;

const contentDir = fileURLToPath(new URL('../content', import.meta.url));
const pagesDir = fileURLToPath(new URL('../docs-pages', import.meta.url));

interface Built {
  generated: Generated;
  /** Address → JSON. */
  served: Map<string, string>;
  addresses: Record<string, string>;
  groups: Record<string, string>;
}

/** A group's hash: of every file's path and JSON, in path order. */
export function groupHash(files: Map<string, string>) {
  const hash = createHash('sha256');
  for (const name of [...files.keys()].sort()) hash.update(name).update('\0').update(files.get(name)!).update('\0');
  return hash.digest('hex').slice(0, 10);
}

export function build(generated = generate(contentDir, pagesDir)): Built {
  const served = new Map<string, string>();
  const addresses: Record<string, string> = {};
  for (const [name, json] of generated.files) {
    const hash = createHash('sha256').update(json).digest('hex').slice(0, 10);
    const address = `/docs-data/${name.replace(/\.json$/, '').replace(/\//g, '-')}.${hash}.json`;
    served.set(address, json);
    addresses[name] = address;
  }
  const groups: Record<string, string> = {};
  for (const [name, files] of generated.groups) {
    const base = `/docs-data/${name}.${groupHash(files)}`;
    for (const [path, json] of files) served.set(`${base}/${path}`, json);
    groups[name] = base;
  }
  return { generated, served, addresses, groups };
}

function sitemap(urls: string[]) {
  const escape = (u: string) => u.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls
    .map((u) => `<url><loc>${escape(SITE + u)}</loc></url>`)
    .join('\n')}\n</urlset>\n`;
}

const ROBOTS = `User-agent: *\nAllow: /docs\nDisallow: /api/\n\nSitemap: ${SITE}/sitemap.xml\n`;

export function docsData(): Plugin {
  let current: Built | undefined;
  const get = () => (current ??= build());
  return {
    name: 'romevi-docs-data',
    resolveId(id) {
      return id === VIRTUAL ? RESOLVED : undefined;
    },
    load(id) {
      if (id !== RESOLVED) return;
      const { generated, addresses, groups } = get();
      return `export default ${JSON.stringify({ ...generated.manifest, files: addresses, groups })};`;
    },
    buildStart() {
      const { generated } = get();
      for (const w of generated.warnings) this.warn(w);
    },
    generateBundle() {
      const { served, generated } = get();
      for (const [address, json] of served) this.emitFile({ type: 'asset', fileName: address.slice(1), source: json });
      this.emitFile({ type: 'asset', fileName: 'sitemap.xml', source: sitemap(generated.urls) });
      this.emitFile({ type: 'asset', fileName: 'robots.txt', source: ROBOTS });
    },
    configureServer(server: ViteDevServer) {
      server.watcher.add([contentDir, pagesDir]);
      const changed = (file: string) => {
        const path = file.replace(/\\/g, '/');
        if (!path.includes('/web/content/') && !path.includes('/web/docs-pages/')) return;
        current = undefined;
        const module = server.moduleGraph.getModuleById(RESOLVED);
        if (module) server.moduleGraph.invalidateModule(module);
        server.ws.send({ type: 'full-reload' });
      };
      server.watcher.on('change', changed);
      server.watcher.on('add', changed);
      server.middlewares.use((req, res, next) => {
        const url = req.url?.split('?')[0] ?? '';
        const body =
          url === '/sitemap.xml' ? sitemap(get().generated.urls) : url === '/robots.txt' ? ROBOTS : url.startsWith('/docs-data/') ? get().served.get(url) : undefined;
        if (body === undefined) return next();
        res.setHeader('Content-Type', url.endsWith('.json') ? 'application/json' : url.endsWith('.xml') ? 'application/xml' : 'text/plain');
        res.end(body);
      });
    },
  };
}
