/*
 * Markdown to HTML for the docs, at build time: heading anchors, highlighted code with a copy
 * button, tables that scroll on phones, and links rewritten to the site's addresses
 * (`ref:<kind>/<name>` to the reference, `other.md#part` to the guide).
 */
import MarkdownIt, { type Env as MdEnv, type Token } from 'markdown-it';
import hljs from 'highlight.js/lib/core';
import lua from 'highlight.js/lib/languages/lua';
import ini from 'highlight.js/lib/languages/ini';
import xml from 'highlight.js/lib/languages/xml';
import css from 'highlight.js/lib/languages/css';
import javascript from 'highlight.js/lib/languages/javascript';
import bash from 'highlight.js/lib/languages/bash';
import powershell from 'highlight.js/lib/languages/powershell';
import json from 'highlight.js/lib/languages/json';
import sql from 'highlight.js/lib/languages/sql';
import type { Heading } from '../src/docs/types.ts';

hljs.registerLanguage('lua', lua);
hljs.registerLanguage('ini', ini);
hljs.registerLanguage('xml', xml);
hljs.registerLanguage('css', css);
hljs.registerLanguage('javascript', javascript);
hljs.registerLanguage('bash', bash);
hljs.registerLanguage('powershell', powershell);
hljs.registerLanguage('json', json);
hljs.registerLanguage('sql', sql);

/** Fence name → [highlight.js language, label]. */
const LANGUAGES: Record<string, [string | null, string]> = {
  lua: ['lua', 'Lua'],
  cfg: ['ini', 'server.cfg'],
  ini: ['ini', 'INI'],
  toml: ['ini', 'TOML'],
  html: ['xml', 'HTML'],
  xml: ['xml', 'XML'],
  css: ['css', 'CSS'],
  js: ['javascript', 'JavaScript'],
  javascript: ['javascript', 'JavaScript'],
  sh: ['bash', 'Shell'],
  bash: ['bash', 'Shell'],
  shell: ['bash', 'Shell'],
  powershell: ['powershell', 'PowerShell'],
  ps1: ['powershell', 'PowerShell'],
  json: ['json', 'JSON'],
  sql: ['sql', 'SQL'],
  text: [null, 'Text'],
  '': [null, ''],
};

export function escapeHtml(text: string) {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

const COPY_ICON =
  '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>';

/** A code block as the site draws it: a bar with the language (or `title`) and a copy button, then the code. */
export function codeBlock(code: string, fence: string, title?: string): string {
  const [language, known] = LANGUAGES[fence.toLowerCase()] ?? [hljs.getLanguage(fence) ? fence : null, fence];
  const label = title ?? known;
  const body = language ? hljs.highlight(code, { language, ignoreIllegals: true }).value : escapeHtml(code);
  const name = label ? `<span class="doc-code-lang">${escapeHtml(label)}</span>` : '<span></span>';
  return (
    `<div class="doc-code">` +
    `<div class="doc-code-bar">${name}<button type="button" class="doc-copy" aria-label="Copy code">${COPY_ICON}</button></div>` +
    `<pre><code class="hljs${language ? ` language-${language}` : ''}">${body.replace(/\n$/, '')}</code></pre></div>`
  );
}

/** GitHub's heading ids: lower case, punctuation dropped, spaces to hyphens. */
export function slugify(text: string) {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-');
}

export interface LinkContext {
  /** The guide's own path in docs/site: `owners/install.md`. */
  file: string;
  /** `ref:` id → address, or undefined when the reference has no such entry. */
  resolveRef: (id: string) => string | undefined;
  /** A guide file (`owners/install.md`) → address. */
  guideUrl: (file: string) => string | undefined;
  /** Problems worth a warning: a link to nowhere. */
  warn: (message: string) => void;
}

function resolvePath(from: string, target: string) {
  const parts = from.split('/').slice(0, -1);
  for (const part of target.split('/')) {
    if (part === '..') parts.pop();
    else if (part !== '.' && part !== '') parts.push(part);
  }
  return parts.join('/');
}

/** A `ref:` id as written, though Markdown percent-encodes `<` and `>` in a link (`group.<name>`). */
export function refId(href: string) {
  try {
    return decodeURI(href);
  } catch {
    return href;
  }
}

function rewriteHref(raw: string, ctx: LinkContext): { href?: string; external?: boolean } {
  const href = raw.startsWith('ref:') ? refId(raw) : raw;
  if (href.startsWith('ref:')) {
    const url = ctx.resolveRef(href);
    if (!url) ctx.warn(`${ctx.file}: ${href} is not in the reference`);
    return { href: url };
  }
  if (/^[a-z]+:/i.test(href)) return { href, external: !href.startsWith('https://portal.romevi.net') };
  if (href.startsWith('#')) return { href };
  const [path, anchor] = href.split('#');
  if (path!.endsWith('.md')) {
    const file = resolvePath(ctx.file, path!);
    const url = ctx.guideUrl(file);
    if (!url) {
      ctx.warn(`${ctx.file}: a link to ${href}, which is not a guide`);
      return { href: undefined };
    }
    return { href: anchor ? `${url}#${anchor}` : url };
  }
  return { href };
}

function inlineText(token: Token) {
  return (token.children ?? []).map((c) => (c.type === 'text' || c.type === 'code_inline' ? c.content : '')).join('');
}

function makeRenderer() {
  const md = new MarkdownIt({ html: false, linkify: false, typographer: false });
  md.renderer.rules.fence = (tokens, i) => {
    const token = tokens[i]!;
    return codeBlock(token.content, token.info.trim().split(/\s+/)[0] ?? '');
  };
  md.renderer.rules.code_block = (tokens, i) => codeBlock(tokens[i]!.content, '');
  md.renderer.rules.table_open = () => '<div class="doc-table"><table>';
  md.renderer.rules.table_close = () => '</table></div>';
  md.renderer.rules.link_open = (tokens, i, options, mdEnv, self) => {
    const env = mdEnv as Env;
    const token = tokens[i]!;
    const href = String(token.attrGet('href') ?? '');
    if (env.ctx) {
      const { href: to, external } = rewriteHref(href, env.ctx);
      if (!to) {
        // A link to nowhere: kept as text, marked so it can be told apart.
        env.openDead = true;
        return '<span class="doc-dead-link" title="Not in the reference yet">';
      }
      token.attrSet('href', to);
      if (href.startsWith('ref:')) token.attrSet('data-ref', refId(href).slice(4));
      if (external) {
        token.attrSet('target', '_blank');
        token.attrSet('rel', 'noopener noreferrer');
      }
    }
    return self.renderToken(tokens, i, options);
  };
  // Links never nest: a dead link's close is the next close.
  md.renderer.rules.link_close = (tokens, i, options, mdEnv, self) => {
    const env = mdEnv as Env;
    if (env.openDead) {
      env.openDead = false;
      return '</span>';
    }
    return self.renderToken(tokens, i, options);
  };
  md.renderer.rules.heading_open = (tokens, i, options, mdEnv, self) => {
    const env = mdEnv as Env;
    const token = tokens[i]!;
    const level = Number(token.tag.slice(1));
    const text = inlineText(tokens[i + 1]!);
    if (level === 1) return self.renderToken(tokens, i, options);
    const used = (env.ids ??= new Map<string, number>());
    let id = slugify(text);
    const seen = used.get(id) ?? 0;
    used.set(id, seen + 1);
    if (seen) id = `${id}-${seen}`;
    token.attrSet('id', id);
    (env.allIds ??= new Set()).add(id);
    if (level <= 3) (env.headings ??= []).push({ id, text, level: level as 2 | 3 });
    env.anchor = id;
    return self.renderToken(tokens, i, options);
  };
  md.renderer.rules.heading_close = (tokens, i, options, mdEnv, self) => {
    const env = mdEnv as Env;
    const anchor = env.anchor;
    env.anchor = undefined;
    const close = self.renderToken(tokens, i, options);
    return anchor ? `<a class="doc-anchor" href="#${anchor}" aria-label="Link to this part">#</a>${close}` : close;
  };
  return md;
}

interface Env extends MdEnv {
  ctx?: LinkContext;
  headings?: Heading[];
  ids?: Map<string, number>;
  openDead?: boolean;
  allIds?: Set<string>;
  anchor?: string;
}

const renderer = makeRenderer();

export interface RenderedGuide {
  html: string;
  headings: Heading[];
  /** The h1's text, when the page has one. */
  title?: string;
  /** Plain text by part (`h2`/`h3`), for search. */
  parts: { id: string; heading: string; text: string }[];
  ids: Set<string>;
}

/** Renders a guide. The h1 is left out: the page draws its title itself. */
export function renderGuide(source: string, ctx: LinkContext): RenderedGuide {
  const env: Env = { ctx };
  const tokens = renderer.parse(source, env);
  let title: string | undefined;
  const h1 = tokens.findIndex((t) => t.type === 'heading_open' && t.tag === 'h1');
  if (h1 >= 0) {
    title = inlineText(tokens[h1 + 1]!);
    tokens.splice(h1, 3);
  }
  const html = renderer.renderer.render(tokens, renderer.options, env);

  // Plain text by part, for search.
  const parts: RenderedGuide['parts'] = [{ id: '', heading: '', text: '' }];
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i]!;
    if (t.type === 'heading_open' && (t.tag === 'h2' || t.tag === 'h3')) {
      parts.push({ id: String(t.attrGet('id') ?? ''), heading: inlineText(tokens[i + 1]!), text: '' });
      i++;
      continue;
    }
    const text = t.type === 'inline' ? inlineText(t) : '';
    if (text) parts[parts.length - 1]!.text += `${text} `;
  }
  return { html, headings: env.headings ?? [], title, parts: parts.filter((p) => p.heading || p.text.trim()), ids: env.allIds ?? new Set() };
}

/** A reference field's Markdown: inline (a summary, a parameter's doc) or blocks. */
export function renderText(text: string, ctx: Pick<LinkContext, 'resolveRef'>, inline = false): string {
  if (!text) return '';
  const env: Env = {
    ctx: { file: 'romevi-api.json', resolveRef: ctx.resolveRef, guideUrl: () => undefined, warn: () => {} },
  };
  return inline ? renderer.renderInline(text, env) : renderer.render(text, env);
}
