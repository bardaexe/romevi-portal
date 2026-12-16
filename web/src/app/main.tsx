// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { QueryClientProvider } from '@tanstack/react-query';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { RouterProvider } from 'react-router';
import { Toaster } from 'sonner';
import { queryClient } from './query-client';
import { router } from './router';
import { startBotId, VercelInsights } from './vercel';
import '../index.css';

startBotId();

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
      <VercelInsights />
    </QueryClientProvider>
  </StrictMode>,
);
