// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { MutationCache, QueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { isClientError } from '@/lib/api';

/** How long fetched data counts as fresh before a page that shows it fetches it again. */
const STALE_MS = 15_000;
/** Times a failed query is tried again. */
const RETRIES = 2;

/** A client error (4xx) is the answer: asking again would get the same one. */
function retry(count: number, error: unknown): boolean {
  return !isClientError(error) && count < RETRIES;
}

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: STALE_MS,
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
