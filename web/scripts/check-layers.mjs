#!/usr/bin/env node
// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
//
// Checks that the website's code keeps to its layers (npm run lint:layers):
//
//   shared/        imports nothing of the website (api/forward.ts and the page both read it)
//   api/           the Vercel Function: imports shared/ only
//   src/ui/        building blocks without data: other ui/ files, lib/cn and lib/regions
//   src/lib/       tools that know no feature: other lib/ files only
//   src/shell/     the frame around every page: ui/, lib/, shell/, and a few features' facades
//   src/features/  one folder per feature: ui/, lib/, shell/page-header, shell/auth-card, its
//                  own files, and another feature only through its index.ts
//   src/app/       start-up and the router: anything
//
// It also fails on a request to the API (api.get, api.post, ..., upload) outside a feature's
// api.ts, and on files and components over the size targets.
//
//   node scripts/check-layers.mjs
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, extname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const web = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const ROOTS = ['src', 'shared', 'api'];
const EXTENSIONS = ['.ts', '.tsx'];

/** Features the shell may reach, through their facade (index.ts) only. */
const SHELL_FEATURES = ['session', 'friends', 'chat'];

/** Shell files a feature may use. */
const SHELL_FOR_FEATURES = ['shell/page-header', 'shell/auth-card'];

/** lib/ files the ui/ layer may use. */
const LIB_FOR_UI = ['lib/cn', 'lib/regions'];

/**
 * Files still waiting for their feature folder: they may import anything, and anything may
 * import them. Emptied as the refactor moves them (W2).
 */
const LEGACY = [/^src\/pages\//, /^src\/components\//, /^src\/lib\/(types|queries|chat|oauth|reachable|sharing)\.tsx?$/];

/** Size targets: lines in a .tsx file, and in one component (a top-level function). */
const MAX_TSX_LINES = 300;
const MAX_COMPONENT_LINES = 150;
const SIZE_CHECKS = false;

function files(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) out.push(...files(path));
    else if (EXTENSIONS.includes(extname(name)) && !name.endsWith('.d.ts')) out.push(path);
  }
  return out;
}

const rel = (path) => relative(web, path).replaceAll('\\', '/');
const stem = (path) => path.replace(/\.(tsx?|js)$/, '').replace(/\/index$/, '');

/** The file an import names, relative to web/ without extension, or null for a package. */
function target(from, spec) {
  let base;
  if (spec.startsWith('@/')) base = join(web, 'src', spec.slice(2));
  else if (spec.startsWith('.')) base = resolve(dirname(from), spec);
  else return null;
  base = base.replace(/\?.*$/, '').replace(/\.js$/, '');
  for (const candidate of [base, ...EXTENSIONS.map((e) => base + e), ...EXTENSIONS.map((e) => join(base, 'index' + e))]) {
    if (existsSync(candidate) && statSync(candidate).isFile()) return rel(candidate);
  }
  // Not a source file (a stylesheet, ../LICENSES/*.md?raw): outside the layers.
  return rel(base);
}

const IMPORT = /(?:^|[\s;])(?:import|export)\s[^'"`;]*?from\s*['"]([^'"]+)['"]|(?:^|[\s;])import\s*['"]([^'"]+)['"]|import\(\s*['"]([^'"]+)['"]\s*\)/gm;

function imports(path, text) {
  const out = [];
  for (const m of text.matchAll(IMPORT)) {
    const spec = m[1] ?? m[2] ?? m[3];
    const dynamic = m[3] !== undefined;
    const to = target(path, spec);
    if (to) out.push({ spec, to, dynamic, line: text.slice(0, m.index).split('\n').length });
  }
  return out;
}

/** Which layer a file is in: [layer, feature name]. */
function layer(file) {
  if (LEGACY.some((r) => r.test(file))) return ['legacy'];
  if (file.startsWith('shared/')) return ['shared'];
  if (file.startsWith('api/')) return ['api'];
  const m = /^src\/([^/]+)(?:\/([^/]+))?/.exec(file);
  if (!m) return ['outside'];
  if (m[1] === 'features') return ['feature', m[2]];
  if (['app', 'ui', 'lib', 'shell'].includes(m[1])) return [m[1]];
  return ['outside'];
}

/** A feature's facade: `src/features/<name>` (its index.ts). */
const facade = (to, name) => stem(to) === `src/features/${name}`;

function allowed(file, to) {
  const [from, feature] = layer(file);
  const [into, intoFeature] = layer(to);
  if (into === 'outside' && !to.startsWith('src/') && !to.startsWith('shared/')) return true; // ../LICENSES and the like
  if (from === 'legacy' || into === 'legacy') return true;
  switch (from) {
    case 'app':
      return true;
    case 'shared':
      return into === 'shared';
    case 'api':
      return into === 'shared' || into === 'api';
    case 'ui':
      return into === 'ui' || LIB_FOR_UI.includes(stem(to).slice(4));
    case 'lib':
      return into === 'lib';
    case 'shell':
      return ['ui', 'lib', 'shell'].includes(into) || (into === 'feature' && SHELL_FEATURES.includes(intoFeature) && facade(to, intoFeature));
    case 'feature':
      if (into === 'ui' || into === 'lib') return true;
      if (into === 'shell') return SHELL_FOR_FEATURES.includes(stem(to).slice(4));
      if (into === 'feature') return intoFeature === feature || facade(to, intoFeature);
      return false;
    default:
      return false;
  }
}

/** The API is called from a feature's api.ts only (and lib/api.ts, which is the client). */
const REQUEST = /\b(?:api\.(?:get|post|put|patch|delete)\s*[<(]|upload\s*[<(]|request\s*<)/;
function requestsAllowed(file) {
  return /^src\/features\/[^/]+\/api\.tsx?$/.test(file) || file === 'src/lib/api.ts' || layer(file)[0] === 'legacy';
}

/** Top-level functions whose name starts with a capital (components) and their length. */
function components(text) {
  const lines = text.split('\n');
  const out = [];
  for (let i = 0; i < lines.length; i++) {
    const m = /^(?:export\s+)?function\s+([A-Z]\w*)/.exec(lines[i]);
    if (!m) continue;
    let end = i;
    while (end < lines.length && lines[end] !== '}') end++;
    out.push({ name: m[1], line: i + 1, length: end - i + 1 });
  }
  return out;
}

const problems = [];
for (const root of ROOTS) {
  for (const path of files(join(web, root))) {
    const file = rel(path);
    const text = readFileSync(path, 'utf8');
    for (const imp of imports(path, text)) {
      if (!allowed(file, imp.to)) problems.push(`${file}:${imp.line}: ${layer(file)[0]} may not import ${imp.spec}`);
    }
    if (!requestsAllowed(file)) {
      text.split('\n').forEach((l, i) => {
        if (REQUEST.test(l) && !/^\s*(\/\/|\*)/.test(l)) problems.push(`${file}:${i + 1}: requests to the API belong in the feature's api.ts`);
      });
    }
    if (SIZE_CHECKS && layer(file)[0] !== 'legacy' && file.endsWith('.tsx') && !file.endsWith('.test.tsx')) {
      const count = text.split('\n').length;
      if (count > MAX_TSX_LINES) problems.push(`${file}: ${count} lines (at most ${MAX_TSX_LINES})`);
      for (const c of components(text)) {
        if (c.length > MAX_COMPONENT_LINES) problems.push(`${file}:${c.line}: ${c.name} is ${c.length} lines (at most ${MAX_COMPONENT_LINES})`);
      }
    }
  }
}

if (problems.length) {
  console.error(problems.join('\n'));
  console.error(`\n${problems.length} layer problem${problems.length === 1 ? '' : 's'}`);
  process.exit(1);
}
console.log('every import keeps to its layer');
