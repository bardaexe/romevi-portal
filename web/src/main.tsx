// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { MutationCache, QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { RouterProvider } from 'react-router';
import { Toaster, toast } from 'sonner';
import { Analytics } from '@vercel/analytics/react';
import { SpeedInsights } from '@vercel/speed-insights/react';
import { initBotId } from 'botid/client/core';
import { PROTECTED_ROUTES } from './lib/protected-routes';
import { ApiError } from './lib/api';
import { router } from './router';
import './index.css';

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 15_000,
      refetchOnWindowFocus: true,
      retry: (count, error) => !(error instanceof ApiError && error.status >= 400 && error.status < 500) && count < 2,
    },
  },
  // Mutations report failures as a toast unless they handle them themselves.
  mutationCache: new MutationCache({
    onError: (error, _vars, _ctx, mutation) => {
      if (mutation.options.onError) return;
      toast.error(error instanceof Error ? error.message : 'Something went wrong.');
    },
  }),
});

// Vercel's Web Analytics, Speed Insights and BotID: only on a Vercel build (vite.config.ts).
const onVercel = import.meta.env.VITE_ON_VERCEL === '1';
if (onVercel) initBotId({ protect: PROTECTED_ROUTES });

const root = document.getElementById('root');
if (!root) throw new Error('missing #root');

createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
      <Toaster
        theme="dark"
        position="bottom-right"
        offset={24}
        // Phones: clear of the home indicator and the rounded corners.
        mobileOffset={{ bottom: 'calc(16px + env(safe-area-inset-bottom))', left: 'max(16px, env(safe-area-inset-left))', right: 'max(16px, env(safe-area-inset-right))' }}
        gap={8}
        visibleToasts={4}
        containerAriaLabel="Notifications"
      />
      {onVercel && (
        <>
          <Analytics />
          <SpeedInsights />
        </>
      )}
    </QueryClientProvider>
  </StrictMode>,
);
