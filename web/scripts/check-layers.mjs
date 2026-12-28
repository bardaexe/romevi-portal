#!/usr/bin/env node
// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
//
// Checks that the website's code keeps to its layers (npm run lint:layers):
//
//   shared/        imports nothing of the website (api/, build/ and the page read it)
//   api/           the Vercel Functions: import shared/ only
//   packages/      code other ROME VI apps build from too, each package by itself: it imports
//                  its own files, and only the npm packages its package.json names, in the
//                  ranges the website has. The website uses it by its name, as any npm package.
//   src/ui/        building blocks without data: other ui/ files, lib/class-names and lib/regions
//   src/lib/       tools that know no feature: other lib/ files only
//   src/shell/     the frame around every page: shared/, ui/, lib/, shell/, and a few features' facades
//   src/features/  one folder per feature: shared/, ui/, lib/, shell/page-header, shell/auth-card, its
//                  own files, and another feature only through its index.ts, or its ui.ts:
//                  components only code that is itself loaded later uses, kept out of the
//                  shell's first load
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
const ROOTS = ['src', 'shared', 'api', 'packages/social/src'];
const EXTENSIONS = ['.ts', '.tsx'];

/** Features the shell may reach, through their facade (index.ts) only. */
const SHELL_FEATURES = ['session', 'social', 'bans'];

/** Shell files a feature may use. */
const SHELL_FOR_FEATURES = ['shell/page-header', 'shell/auth-card'];

/** lib/ files the ui/ layer may use. */
const LIB_FOR_UI = ['lib/class-names', 'lib/regions'];


/** Size targets: lines in a .tsx file, and in one component (a top-level function). */
const MAX_TSX_LINES = 300;
const MAX_COMPONENT_LINES = 150;
const SIZE_CHECKS = true;

function files(directory) {
  const found = [];
  for (const name of readdirSync(directory)) {
    const path = join(directory, name);
    if (statSync(path).isDirectory()) found.push(...files(path));
    else if (EXTENSIONS.includes(extname(name)) && !name.endsWith('.d.ts')) found.push(path);
  }
  return found;
}

const relativeToWeb = (path) => relative(web, path).replaceAll('\\', '/');
const stem = (path) => path.replace(/\.(tsx?|js)$/, '').replace(/\/index$/, '');

/** The file an import names, relative to web/ without extension, or null for a package. */
function target(from, specifier) {
  let base;
  if (specifier.startsWith('@/')) base = join(web, 'src', specifier.slice('@/'.length));
  else if (specifier.startsWith('.')) base = resolve(dirname(from), specifier);
  else return null;
  base = base.replace(/\?.*$/, '').replace(/\.js$/, '');
  for (const candidate of [base, ...EXTENSIONS.map((extension) => base + extension), ...EXTENSIONS.map((extension) => join(base, 'index' + extension))]) {
    if (existsSync(candidate) && statSync(candidate).isFile()) return relativeToWeb(candidate);
  }
  // Not a source file (a stylesheet, ../LICENSES/*.md?raw): outside the layers.
  return relativeToWeb(base);
}

const IMPORT = /(?:^|[\s;])(?:import|export)\s[^'"`;]*?from\s*['"]([^'"]+)['"]|(?:^|[\s;])import\s*['"]([^'"]+)['"]|import\(\s*['"]([^'"]+)['"]\s*\)/gm;

function imports(path, text) {
  const found = [];
  for (const match of text.matchAll(IMPORT)) {
    const specifier = match[1] ?? match[2] ?? match[3];
    const dynamic = match[3] !== undefined;
    const to = target(path, specifier);
    const at = match.index + match[0].search(/\S/);
    if (to) found.push({ specifier, to, dynamic, line: text.slice(0, at).split('\n').length });
  }
  return found;
}

/** Which layer a file is in: [layer, feature name]. */
function layer(file) {
  if (file.startsWith('shared/')) return ['shared'];
  if (file.startsWith('api/')) return ['api'];
  const inPackage = /^packages\/([^/]+)\/src\//.exec(file);
  if (inPackage) return ['package', inPackage[1]];
  const match = /^src\/([^/]+)(?:\/([^/]+))?/.exec(file);
  if (!match) return ['outside'];
  if (match[1] === 'features') return ['feature', match[2]];
  if (['app', 'ui', 'lib', 'shell'].includes(match[1])) return [match[1]];
  return ['outside'];
}

/** A feature's facade: `src/features/<name>` (its index.ts). */
const facade = (to, name) => stem(to) === `src/features/${name}`;
/** A feature's second facade, for components only lazily loaded code uses: its ui.ts. */
const uiFacade = (to, name) => stem(to) === `src/features/${name}/ui`;

function allowed(file, to) {
  const [from, feature] = layer(file);
  const [into, intoFeature] = layer(to);
  if (from === 'package') return into === 'package' && intoFeature === feature;
  if (into === 'outside' && !to.startsWith('src/') && !to.startsWith('shared/')) return true; // ../LICENSES and the like
  switch (from) {
    case 'app':
      return true;
    case 'shared':
      return into === 'shared';
    case 'api':
      return into === 'shared' || into === 'api';
    case 'ui':
      return into === 'ui' || LIB_FOR_UI.includes(stem(to).slice('src/'.length));
    case 'lib':
      return into === 'lib';
    case 'shell':
      return ['shared', 'ui', 'lib', 'shell'].includes(into) || (into === 'feature' && SHELL_FEATURES.includes(intoFeature) && facade(to, intoFeature));
    case 'feature':
      if (into === 'shared' || into === 'ui' || into === 'lib') return true;
      if (into === 'shell') return SHELL_FOR_FEATURES.includes(stem(to).slice('src/'.length));
      if (into === 'feature') return intoFeature === feature || facade(to, intoFeature) || uiFacade(to, intoFeature);
      return false;
    default:
      return false;
  }
}

/** The API is called from a feature's api.ts only (and lib/api.ts, which is the client). */
const REQUEST = /\b(?:api\.(?:get|post|put|patch|delete)\s*[<(]|upload\s*[<(]|request\s*<)/;
function requestsAllowed(file) {
  return /^src\/features\/[^/]+\/api\.tsx?$/.test(file) || file === 'src/lib/api.ts';
}

/** Top-level functions whose name starts with a capital (components) and their length. */
function components(text) {
  const lines = text.split('\n');
  const found = [];
  for (let i = 0; i < lines.length; i++) {
    const match = /^(?:export\s+)?function\s+([A-Z]\w*)/.exec(lines[i]);
    if (!match) continue;
    let end = i;
    while (end < lines.length && lines[end] !== '}') end++;
    found.push({ name: match[1], line: i + 1, length: end - i + 1 });
  }
  return found;
}

/** The npm packages a shared package's source uses but its package.json does not name. */
function unnamedPackages(name) {
  const manifest = JSON.parse(readFileSync(join(web, 'packages', name, 'package.json'), 'utf8'));
  const named = { ...manifest.dependencies, ...manifest.peerDependencies };
  const own = JSON.parse(readFileSync(join(web, 'package.json'), 'utf8')).dependencies;
  const found = [];
  // The website installs these: a range that moved on here must move there, or the launcher builds
  // the same source with another version. Peers are the host's choice.
  for (const [dependency, range] of Object.entries(manifest.dependencies)) {
    if (own[dependency] !== range) found.push(`packages/${name}/package.json: ${dependency} is ${range}, the website has ${own[dependency]}`);
  }
  for (const path of files(join(web, 'packages', name, 'src'))) {
    for (const match of readFileSync(path, 'utf8').matchAll(IMPORT)) {
      const specifier = match[1] ?? match[2] ?? match[3];
      if (specifier.startsWith('.')) continue;
      const dependency = specifier.split('/').slice(0, specifier.startsWith('@') ? 2 : 1).join('/');
      if (!(dependency in named)) found.push(`${relativeToWeb(path)}: ${dependency} is not in the package's package.json`);
    }
  }
  return found;
}

const problems = unnamedPackages('social');
for (const root of ROOTS) {
  for (const path of files(join(web, root))) {
    const file = relativeToWeb(path);
    const text = readFileSync(path, 'utf8');
    for (const imported of imports(path, text)) {
      if (!allowed(file, imported.to)) problems.push(`${file}:${imported.line}: ${layer(file)[0]} may not import ${imported.specifier}`);
    }
    if (!requestsAllowed(file)) {
      text.split('\n').forEach((line, i) => {
        if (REQUEST.test(line) && !/^\s*(\/\/|\*)/.test(line)) problems.push(`${file}:${i + 1}: requests to the API belong in the feature's api.ts`);
      });
    }
    if (SIZE_CHECKS && file.endsWith('.tsx') && !file.endsWith('.test.tsx')) {
      const count = text.split('\n').length;
      if (count > MAX_TSX_LINES) problems.push(`${file}: ${count} lines (at most ${MAX_TSX_LINES})`);
      for (const component of components(text)) {
        if (component.length > MAX_COMPONENT_LINES) problems.push(`${file}:${component.line}: ${component.name} is ${component.length} lines (at most ${MAX_COMPONENT_LINES})`);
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
