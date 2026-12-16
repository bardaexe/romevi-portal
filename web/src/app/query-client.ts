// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { MutationCache, QueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { ApiError } from '@/lib/api';

/** A client error (4xx) is the answer: asking again would get the same one. */
function retry(count: number, error: unknown): boolean {
  return !(error instanceof ApiError && error.status >= 400 && error.status < 500) && count < 2;
}

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 15_000,
      refetchOnWindowFocus: true,
      // Polls (refetchInterval) run only while a page that shows the data is open, and stop in a
      // hidden tab; coming back to the tab fetches once (refetchOnWindowFocus).
      refetchIntervalInBackground: false,
      retry,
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
