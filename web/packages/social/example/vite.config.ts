// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';

// No alias: `@romevi/social` is found through the package's own `exports`, as an installed one is.
export default defineConfig({
  root: fileURLToPath(new URL('.', import.meta.url)),
  // The default pictures, which every host serves at its root.
  publicDir: fileURLToPath(new URL('../../../public', import.meta.url)),
  plugins: [react(), tailwindcss()],
  server: { port: 5180, strictPort: true },
  build: { outDir: fileURLToPath(new URL('../../../dist-social-example', import.meta.url)), emptyOutDir: true, target: 'es2022' },
});
