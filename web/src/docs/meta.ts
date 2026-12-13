import { useEffect } from 'react';

const SITE = 'https://portal.romevi.net';

function tag(selector: string, create: () => HTMLElement) {
  let el = document.head.querySelector<HTMLElement>(selector);
  if (!el) {
    el = create();
    document.head.appendChild(el);
  }
  return el;
}

/** The page's title, description and canonical address, for search engines and link previews. */
export function useDocMeta(title: string, description: string, path: string) {
  useEffect(() => {
    document.title = title ? `${title} · ROME VI Docs` : 'ROME VI Docs';
    const meta = tag('meta[name="description"]', () => Object.assign(document.createElement('meta'), { name: 'description' }));
    meta.setAttribute('content', description);
    const canonical = tag('link[rel="canonical"]', () => Object.assign(document.createElement('link'), { rel: 'canonical' }));
    canonical.setAttribute('href', SITE + path);
    for (const [property, value] of [
      ['og:title', document.title],
      ['og:description', description],
      ['og:url', SITE + path],
    ] as const) {
      const og = tag(`meta[property="${property}"]`, () => {
        const m = document.createElement('meta');
        m.setAttribute('property', property);
        return m;
      });
      og.setAttribute('content', value);
    }
  }, [title, description, path]);
}

/** Leaving the docs: the portal's pages have no description or canonical address of their own. */
export function clearDocMeta() {
  for (const el of document.head.querySelectorAll('link[rel="canonical"], meta[property^="og:"]')) el.remove();
}
