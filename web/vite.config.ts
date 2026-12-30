// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/// <reference types="vitest/config" />
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath } from 'node:url';
import { publicPages } from './build/public-pages.ts';

const SOCIAL = fileURLToPath(new URL('./packages/social/src', import.meta.url));

/**
 * Modules up to this size that several pages use go in one file: a file each was some twenty more
 * requests on a first visit, and each request is billed. Larger ones stay with the pages that use them.
 */
const SMALL_MODULE_BYTES = 3_000;

// In development the API runs on :8080 and is reached through this proxy, so the browser sees
// one origin, exactly as behind Caddy in production.
export default defineConfig({
  plugins: [react(), tailwindcss(), publicPages()],
  // Vercel sets VERCEL=1 while building: the page then loads Vercel's analytics and BotID.
  define: { 'import.meta.env.VITE_ON_VERCEL': JSON.stringify(process.env.VERCEL === '1' ? '1' : '') },
  resolve: {
    alias: [
      { find: '@', replacement: fileURLToPath(new URL('./src', import.meta.url)) },
      // The shared package from its source beside us (packages/social/package.json's `exports`).
      { find: /^@romevi\/social$/, replacement: `${SOCIAL}/index.ts` },
      { find: /^@romevi\/social\/support$/, replacement: `${SOCIAL}/support/index.ts` },
      { find: /^@romevi\/social\/profile$/, replacement: `${SOCIAL}/people/index.ts` },
      { find: /^@romevi\/social\//, replacement: `${SOCIAL}/` },
    ],
  },
  server: {
    port: 5173,
    strictPort: true,
    // The licenses page shows ../LICENSES/ROMEVI-1.0.md (imported ?raw).
    fs: { allow: ['.', '../LICENSES'] },
    proxy: { '/api': { target: 'http://127.0.0.1:8080' } },
  },
  build: {
    target: 'es2022',
    sourcemap: false,
    // Hashed file names: Caddy caches /assets/* forever.
    assetsDir: 'assets',
    // Libraries change less often than the app: separate chunks stay cached across releases.
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: 'react', test: /node_modules[\\/](react|react-dom|scheduler)[\\/]/ },
            { name: 'router', test: /node_modules[\\/]react-router[\\/]/ },
            { name: 'query', test: /node_modules[\\/]@tanstack[\\/]/ },
            { name: 'shared', minShareCount: 2, maxModuleSize: SMALL_MODULE_BYTES, priority: -1 },
          ],
        },
      },
    },
  },
  test: {
    environment: 'jsdom',
  },
});
