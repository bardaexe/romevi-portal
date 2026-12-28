// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { NOT_AFFILIATED, PORTAL, PUBLIC_PAGES, SITE_LINKS, type PageHead } from './public-pages.js';

// Writes a page's title, description and share tags into the website's one HTML file, for readers
// that run no JavaScript: search engines' first look, and the cards chat apps make of a link.
// Used while building (build/public-pages.ts) and for a server's page (api/server-page.ts).

/** The part of index.html that is replaced. */
const HEAD = /<!--page-->[\s\S]*?<!--\/page-->/;
const ROOT = '<div id="root"></div>';

/** The share picture of every page that has none of its own. */
const PICTURE = '/og.png';

/** Text as HTML: server owners write some of it. */
export function escapeHtml(text: string) {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

function headTags(head: PageHead) {
  const title = escapeHtml(head.title);
  const description = escapeHtml(head.description);
  const picture = escapeHtml(PORTAL + (head.picture ?? PICTURE));
  return [
    `<title>${title}</title>`,
    `<meta name="description" content="${description}" />`,
    ...(head.hidden ? ['<meta name="robots" content="noindex" />'] : []),
    ...(head.path ? [`<link rel="canonical" href="${escapeHtml(PORTAL + head.path)}" />`, `<meta property="og:url" content="${escapeHtml(PORTAL + head.path)}" />`] : []),
    '<meta property="og:type" content="website" />',
    '<meta property="og:site_name" content="ROME VI" />',
    `<meta property="og:title" content="${title}" />`,
    `<meta property="og:description" content="${description}" />`,
    `<meta property="og:image" content="${picture}" />`,
    `<meta name="twitter:card" content="${head.picture && head.smallPicture ? 'summary' : 'summary_large_image'}" />`,
  ].join('\n    ');
}

/** What the page says without JavaScript: its heading, its text, and where to go on. */
function plainBody(heading: string, text: string) {
  const own = Object.values(PUBLIC_PAGES).map((page) => ({ href: page.path as string, label: page.heading as string }));
  const links = [...own, ...SITE_LINKS].map((link) => `<li><a href="${link.href}">${link.label}</a></li>`).join('');
  return `<noscript><main class="mx-auto max-w-[680px] space-y-4 px-6 py-12 text-body text-fg-2"><h1 class="font-display text-title font-semibold text-fg">${escapeHtml(heading)}</h1><p class="whitespace-pre-line">${escapeHtml(text)}</p><ul class="list-disc space-y-1 ps-5 underline">${links}</ul><p class="text-fg-3">${NOT_AFFILIATED}</p></main></noscript>`;
}

/** `shell` (the built index.html) as the page `head` describes. */
export function pageHtml(shell: string, head: PageHead, body?: { heading: string; text: string }) {
  if (!HEAD.test(shell) || !shell.includes(ROOT)) throw new Error('index.html lost its <!--page--> part or its #root');
  // Replacements are functions: `$` in a server's name stays a `$`.
  const withHead = shell.replace(HEAD, () => headTags(head));
  return body ? withHead.replace(ROOT, () => `${ROOT}\n    ${plainBody(body.heading, body.text)}`) : withHead;
}
