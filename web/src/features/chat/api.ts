// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api, ApiError } from '@/lib/api';
import type { Person } from '@/features/friends';

/** Times a failed conversation load is tried again (not when the conversation is gone). */
const RETRIES = 2;

// Messages: the portal's API decides who talks to whom and sends every message; Stream
// carries them live (context.tsx).

/** A conversation as the portal keeps it: who is in it, and whether you can write. */
export interface ConversationView {
  id: string;
  kind: 'direct' | 'group';
  name: string | null;
  owner_id: string | null;
  members: Person[];
  can_send: boolean;
  reason: 'not_friends' | 'cannot_message' | null;
}

/** What the page needs to connect to Stream as you. */
export interface ChatToken {
  api_key: string;
  user_id: string;
  token: string;
  expires: number;
  channel_type: string;
}

export const chatKeys = {
  conversation: (id: string) => ['conversation', id] as const,
};

export function useConversation(id: string) {
  return useQuery({
    queryKey: chatKeys.conversation(id),
    queryFn: ({ signal }) => api.get<ConversationView>(`/chat/conversations/${id}`, signal),
    retry: (failureCount, error) => !(error instanceof ApiError && error.status === 404) && failureCount < RETRIES,
  });
}

export function chatToken() {
  return api.get<ChatToken>('/chat/token');
}

export function markRead(id: string) {
  return api.post(`/chat/conversations/${id}/read`);
}

export function sendMessage(id: string, text: string) {
  return api.post<{ id: string }>(`/chat/conversations/${id}/messages`, { text });
}

/** The conversation with one person, made the first time. */
export function startDirect(user: string) {
  return api.post<{ id: string }>('/chat/direct', { user });
}

export function createGroup(name: string, members: string[]) {
  return api.post<{ id: string }>('/chat/groups', { name, members });
}

export function renameGroup(id: string, name: string) {
  return api.patch<ConversationView>(`/chat/groups/${id}`, { name });
}

export function addMembers(id: string, members: string[]) {
  return api.post<ConversationView>(`/chat/groups/${id}/members`, { members });
}

/** Removes someone from a group; removing yourself leaves it. */
export function removeMember(id: string, user: string) {
  return api.delete(`/chat/groups/${id}/members/${user}`);
}

export function deleteGroup(id: string) {
  return api.delete(`/chat/groups/${id}`);
}
