// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Plugin } from 'vite';
import { pageHtml } from '../shared/page-html.ts';
import { PUBLIC_PAGES } from '../shared/public-pages.ts';

/**
 * After the build, writes an HTML file of its own for each public page (`browse.html`, ...) and
 * the not-found page, all from the built index.html. vercel.json says which address gets which.
 */
export function publicPages(): Plugin {
  let directory = '';
  return {
    name: 'romevi-public-pages',
    apply: 'build',
    configResolved(config) {
      directory = join(config.root, config.build.outDir);
    },
    async closeBundle() {
      const shell = await readFile(join(directory, 'index.html'), 'utf8');
      for (const [name, page] of Object.entries(PUBLIC_PAGES)) await writeFile(join(directory, `${name}.html`), pageHtml(shell, page, page));
      const missing = { title: 'Not found · ROME VI', description: 'That page does not exist.', hidden: true };
      await writeFile(join(directory, '404.html'), pageHtml(shell, missing, { heading: 'Nothing here', text: missing.description }));
    },
  };
}
