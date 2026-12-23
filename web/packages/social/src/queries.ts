// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { MutationCache, QueryClient, useQuery } from '@tanstack/react-query';
import { toast } from 'sonner';
import { isClientError, isRequestFailure } from './errors';
import { useSocial } from './host';
import { englishText, type Text } from './text';

// What the package reads through the host, and how long it keeps it.

/** How long fetched data counts as fresh before a page that shows it fetches it again. */
const STALE_MS = 15_000;
/** Times a failed query is tried again. */
const RETRIES = 2;
/** How often the friends list (who is online, who plays where) refreshes while shown. */
const FRIENDS_REFRESH_MS = 30_000;
/** How often an open ticket looks for new replies. */
const TICKET_REFRESH_MS = 30_000;
/** How long a fetched profile counts as fresh. */
const PROFILE_STALE_MS = 30_000;

const NOT_FOUND = 404;

/** A client error (4xx) is the answer: asking again would get the same one. */
function retry(count: number, error: unknown): boolean {
  return !isClientError(error) && count < RETRIES;
}

/** The query client the package expects: what is refetched when, and failures as toasts. */
export function createQueryClient(text: Text = englishText): QueryClient {
  return new QueryClient({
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
        toast.error(error instanceof Error ? error.message : text('errors.somethingWrong'));
      },
    }),
  });
}

export const socialKeys = {
  friends: ['friends'] as const,
  conversation: (id: string) => ['conversation', id] as const,
  /** Yours, one ticket, and any list a host keeps under it: `ticketsChanged` refreshes them all. */
  tickets: ['tickets'] as const,
  ticket: (id: string) => ['tickets', id] as const,
  /** Every profile: what you changed shows on all of them. */
  profiles: ['profile'] as const,
  profile: (user: string) => ['profile', user] as const,
};

/** Friends and requests. Refreshed every 30 s while in view, for who plays where. */
export function useFriends() {
  const { api } = useSocial();
  return useQuery({ queryKey: socialKeys.friends, queryFn: ({ signal }) => api.friends(signal), refetchInterval: FRIENDS_REFRESH_MS });
}

/** How many requests wait for an answer: for the friends button's dot. */
export function useIncomingCount() {
  return useFriends().data?.incoming.length ?? 0;
}

export function useConversation(id: string) {
  const { api } = useSocial();
  return useQuery({
    queryKey: socialKeys.conversation(id),
    queryFn: ({ signal }) => api.conversation(id, signal),
    retry: (failureCount, error) => !(isRequestFailure(error) && error.status === NOT_FOUND) && failureCount < RETRIES,
  });
}

/** Someone's profile, by id or username. */
export function useProfile(user: string | undefined, enabled = true) {
  const { api } = useSocial();
  return useQuery({
    queryKey: socialKeys.profile(user ?? ''),
    queryFn: ({ signal }) => api.profile(user!, signal),
    enabled: !!user && enabled,
    staleTime: PROFILE_STALE_MS,
  });
}

export function useTickets() {
  const { api } = useSocial();
  return useQuery({ queryKey: socialKeys.tickets, queryFn: ({ signal }) => api.tickets(signal) });
}

export function useTicket(id: string) {
  const { api } = useSocial();
  return useQuery({ queryKey: socialKeys.ticket(id), queryFn: ({ signal }) => api.ticket(id, signal), enabled: id !== '', refetchInterval: TICKET_REFRESH_MS });
}

/** A ticket changed somewhere (an answer, a reply, closed): its lists are fetched again. */
export function ticketsChanged(queryClient: QueryClient) {
  void queryClient.invalidateQueries({ queryKey: socialKeys.tickets });
}
