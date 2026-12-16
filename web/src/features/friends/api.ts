// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How often the friends list (who is online, who plays where) refreshes while shown. */
const REFRESH_MS = 30_000;

// Friends: who they are, whether they play and where, requests and blocks.

export interface Person {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
}

export interface Friend extends Person {
  /** Has the portal or the launcher open, or plays. */
  online: boolean;
  /** On a server now. */
  playing: boolean;
  /** Which one, when it is listed; an unlisted server stays private. */
  server: { id: string; name: string; icon_url: string | null } | null;
}

export interface Friends {
  friends: Friend[];
  incoming: Person[];
  outgoing: Person[];
  blocked: Person[];
}

export const friendKeys = {
  friends: ['friends'] as const,
};

/** Friends and requests. Refreshed every 30 s while the tab is in view, for who plays where. */
export function useFriends() {
  return useQuery({
    queryKey: friendKeys.friends,
    queryFn: ({ signal }) => api.get<Friends>('/friends', signal),
    refetchInterval: REFRESH_MS,
  });
}

/** How many requests wait for an answer: for the friends button's dot. */
export function useIncomingCount() {
  return useFriends().data?.incoming.length ?? 0;
}

/** Asks to be friends; `friends` when they had asked you already. */
export function requestFriend(username: string) {
  return api.post<{ status: 'requested' | 'friends' }>('/friends/requests', { username });
}

export function acceptFriend(id: string) {
  return api.post(`/friends/${id}/accept`);
}

/** Ends a friendship, declines their request or takes yours back. */
export function removeFriend(id: string) {
  return api.delete(`/friends/${id}`);
}

export function block(id: string) {
  return api.put(`/friends/${id}/block`, {});
}

export function unblock(id: string) {
  return api.delete(`/friends/${id}/block`);
}
