// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// A listed server's page (`/browse/<id>`, by vercel.json's rewrite) as HTML that already names the
// server: search engines and the cards chat apps make of a shared link read it without running
// the page. The browser gets the same website as everywhere else.
//
// Only what the server's owner wrote for its page goes in: its name, description and pictures.
// Not its owner's name and not its address.
//
// Environment: as api/forward.ts.
import { pageHtml } from '../shared/page-html.js';
import { PORTAL, PUBLIC_PAGES, type PageHead } from '../shared/public-pages.js';

const SERVER_ID = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i;
/** The longest description search engines and link cards show. */
const DESCRIPTION_MAX = 160;
/** Vercel keeps a server's page this long (seconds), so a shared link does not ask the API each time. */
const KEPT_SECONDS = 60;
const KEPT = `public, max-age=0, s-maxage=${KEPT_SECONDS}, stale-while-revalidate=${KEPT_SECONDS}`;
const NOT_KEPT = 'no-store';

/** The part of the API's answer that is shown. */
interface ServerPage {
  id: string;
  name: string;
  description: string;
  icon_url: string | null;
  banner_url: string | null;
}

type Found = { state: 'found'; server: ServerPage } | { state: 'missing' | 'unavailable' };

async function find(id: string, request: Request): Promise<Found> {
  if (!SERVER_ID.test(id)) return { state: 'missing' };
  const origin = (process.env.PORTAL_API_ORIGIN ?? 'https://api.romevi.net').replace(/\/+$/, '');
  const headers = new Headers({ accept: 'application/json' });
  // The API counts the request for the visitor, not for this function.
  const secret = process.env.PORTAL_PROXY_SECRET;
  const visitor = request.headers.get('x-real-ip');
  if (secret && visitor) {
    headers.set('x-romevi-proxy', secret);
    headers.set('x-romevi-client-ip', visitor);
  }
  try {
    const answer = await fetch(`${origin}/api/v1/public/servers/${id}/page`, { headers });
    if (answer.status === 404) return { state: 'missing' };
    if (!answer.ok) return { state: 'unavailable' };
    return { state: 'found', server: (await answer.json()) as ServerPage };
  } catch {
    return { state: 'unavailable' };
  }
}

/** One line, cut at a word. */
export function shortened(text: string) {
  const line = text.replace(/\s+/g, ' ').trim();
  if (line.length <= DESCRIPTION_MAX) return line;
  const cut = line.slice(0, DESCRIPTION_MAX - 1);
  return `${cut.slice(0, Math.max(cut.lastIndexOf(' '), DESCRIPTION_MAX / 2)).trimEnd()}…`;
}

/** What the server's page says about itself. One without a description stays out of search results. */
export function serverHead(server: ServerPage): PageHead {
  const description = shortened(server.description);
  return {
    title: `${server.name} · ROME VI`,
    description: description || 'A community server for GTA VI on ROME VI.',
    path: `/browse/${server.id}`,
    picture: server.banner_url ?? server.icon_url ?? undefined,
    smallPicture: !server.banner_url,
    hidden: !description,
  };
}

function html(body: string, status: number, cache: string) {
  return new Response(body, { status, headers: { 'content-type': 'text/html; charset=utf-8', 'cache-control': cache } });
}

export async function GET(request: Request): Promise<Response> {
  const url = new URL(request.url);
  const [found, shell] = await Promise.all([
    find(url.searchParams.get('id') ?? '', request),
    fetch(new URL('/index.html', url.origin))
      .then((answer) => (answer.ok ? answer.text() : null))
      .catch(() => null),
  ]);
  if (!shell) return html(`<!doctype html><title>ROME VI</title><p>The page could not be loaded. <a href="${PORTAL}/browse">Server list</a></p>`, 503, NOT_KEPT);
  if (found.state === 'found') {
    const { name, description } = found.server;
    return html(pageHtml(shell, serverHead(found.server), { heading: name, text: description }), 200, KEPT);
  }
  if (found.state === 'missing') {
    const missing = { title: 'Server not found · ROME VI', description: 'It may be unlisted or deleted.', hidden: true };
    return html(pageHtml(shell, missing, { heading: 'Server not found', text: missing.description }), 404, KEPT);
  }
  // The API is away: the page itself says so, and nothing is kept.
  return html(pageHtml(shell, { ...PUBLIC_PAGES.browse, path: undefined }), 503, NOT_KEPT);
}

export const HEAD = GET;
