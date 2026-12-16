// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The website's proxy to the portal API (a Vercel Function). vercel.json sends `/api/*` and
// `/.well-known/oauth-authorization-server` here with the original path in `__romevi_path`.
//
// - Sign-up, sign-in and the other forms in shared/protected-routes.ts pass Vercel BotID first.
// - The API is told the visitor's address (`X-ROMEVI-Client-IP`), which it believes only with
//   the shared secret (`X-ROMEVI-Proxy`), so its per-address limits keep working.
// - Big bodies (asset uploads, launcher downloads) don't fit a Function: vercel.json rewrites
//   those straight to the API.
//
// Environment (Vercel project settings): PORTAL_API_ORIGIN (default https://api.romevi.net) and
// PORTAL_PROXY_SECRET (the API's PORTAL_PROXY_SECRET).
import { checkBotId } from 'botid/server';
import { isProtected } from '../shared/protected-routes.js';

const PATH_PARAM = '__romevi_path';
const HOP_BY_HOP = ['connection', 'keep-alive', 'proxy-authenticate', 'proxy-authorization', 'te', 'trailer', 'transfer-encoding', 'upgrade', 'host', 'content-length'];

function problem(status: number, code: string, message: string): Response {
  return Response.json({ error: { code, message } }, { status, headers: { 'cache-control': 'no-store' } });
}

async function handle(request: Request): Promise<Response> {
  const origin = (process.env.PORTAL_API_ORIGIN ?? 'https://api.romevi.net').replace(/\/+$/, '');
  const secret = process.env.PORTAL_PROXY_SECRET;
  if (!secret) return problem(503, 'unavailable', 'The portal is not configured yet (PORTAL_PROXY_SECRET).');

  const url = new URL(request.url);
  const path = url.searchParams.get(PATH_PARAM) ?? '';
  url.searchParams.delete(PATH_PARAM);
  if (!/^api\/[A-Za-z0-9._~\-/%]*$/.test(path) && path !== '.well-known/oauth-authorization-server') {
    return problem(404, 'not_found', 'Not found.');
  }
  const browserPath = `/${path}`;

  if (isProtected(request.method, browserPath)) {
    const verdict = await checkBotId({ advancedOptions: { headers: Object.fromEntries(request.headers) } });
    if (verdict.isBot) return problem(403, 'bot', 'This request looked automated. Reload the page and try again.');
  }

  const headers = new Headers(request.headers);
  for (const name of HOP_BY_HOP) headers.delete(name);
  const visitor = request.headers.get('x-real-ip') ?? request.headers.get('x-forwarded-for')?.split(',')[0]?.trim() ?? '';
  headers.set('x-romevi-proxy', secret);
  if (visitor) headers.set('x-romevi-client-ip', visitor);
  else headers.delete('x-romevi-client-ip');

  const hasBody = !['GET', 'HEAD'].includes(request.method);
  let upstream: Response;
  try {
    upstream = await fetch(`${origin}${browserPath}${url.search}`, {
      method: request.method,
      headers,
      body: hasBody ? request.body : undefined,
      redirect: 'manual',
      // Streams the request body through (Node's fetch needs this for a stream body).
      duplex: 'half',
    } as RequestInit);
  } catch {
    return problem(502, 'unavailable', 'The portal could not be reached. Try again in a moment.');
  }
  const responseHeaders = new Headers(upstream.headers);
  // fetch already decoded the body; Vercel compresses the answer again.
  for (const name of ['content-encoding', 'content-length', 'transfer-encoding', 'connection']) responseHeaders.delete(name);
  return new Response(upstream.body, { status: upstream.status, statusText: upstream.statusText, headers: responseHeaders });
}

export const GET = handle;
export const HEAD = handle;
export const POST = handle;
export const PUT = handle;
export const PATCH = handle;
export const DELETE = handle;
export const OPTIONS = handle;
