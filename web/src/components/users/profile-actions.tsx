// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Check, Clock, MessageSquare, UserPlus } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { api, ApiError } from '@/lib/api';
import { useChat } from '@/lib/chat';
import { keys } from '@/lib/queries';
import type { Profile } from '@/lib/types';

/** The API's messages are lowercase phrases; shown on their own, they read as sentences. */
export function sentence(message: string) {
  const text = message.charAt(0).toUpperCase() + message.slice(1);
  return /[.!?]$/.test(text) ? text : `${text}.`;
}

function failed(e: unknown) {
  toast.error(e instanceof ApiError ? sentence(e.message) : 'That did not work. Try again.');
}

/**
 * What you can do about someone from their profile or its card: ask to be friends (or accept
 * their request), start a conversation, block or unblock. Each refreshes what it changed.
 */
export function useProfileActions(profile: Profile | undefined) {
  const queryClient = useQueryClient();
  const chat = useChat();
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: ['profile'] });
    void queryClient.invalidateQueries({ queryKey: keys.friends });
  };
  const request = useMutation({
    mutationFn: () =>
      profile!.relation?.friend === 'incoming'
        ? api.post(`/friends/${profile!.id}/accept`).then(() => ({ status: 'friends' as const }))
        : api.post<{ status: 'requested' | 'friends' }>('/friends/requests', { username: profile!.username }),
    onSuccess: (r) => {
      toast.success(r.status === 'friends' ? `You and ${profile!.nickname} are friends now.` : `Friend request sent to ${profile!.nickname}.`);
      refresh();
    },
    onError: failed,
  });
  const remove = useMutation({
    mutationFn: () => api.delete(`/friends/${profile!.id}`),
    onSuccess: refresh,
    onError: failed,
  });
  const block = useMutation({
    mutationFn: (on: boolean) => (on ? api.put(`/friends/${profile!.id}/block`, {}) : api.delete(`/friends/${profile!.id}/block`)),
    onSuccess: (_, on) => {
      toast.success(on ? `${profile!.nickname} is blocked.` : `${profile!.nickname} is unblocked.`);
      refresh();
    },
    onError: failed,
  });
  const message = useMutation({
    mutationFn: () => api.post<{ id: string }>('/chat/direct', { user: profile!.id }),
    onSuccess: (r) => chat.show(r.id),
    onError: failed,
  });
  return { request, remove, block, message };
}

/** The friend and message buttons, as the profile and its card show them. */
export function ProfileButtons({ profile, size = 'md' }: { profile: Profile; size?: 'sm' | 'md' }) {
  const { request, message } = useProfileActions(profile);
  const r = profile.relation;
  if (!r || r.me) return null;
  return (
    <>
      {r.friend === 'friends' ? (
        <Button size={size} variant="ghost" disabled className="disabled:opacity-100">
          <Check /> Friends
        </Button>
      ) : r.friend === 'outgoing' ? (
        <Button size={size} variant="ghost" disabled className="disabled:opacity-100">
          <Clock /> Request sent
        </Button>
      ) : (
        r.can_request && (
          <Button size={size} variant={r.can_message ? 'secondary' : 'primary'} loading={request.isPending} onClick={() => request.mutate()}>
            {r.friend === 'incoming' ? <Check /> : <UserPlus />}
            {r.friend === 'incoming' ? 'Accept request' : 'Add friend'}
          </Button>
        )
      )}
      {r.can_message && (
        <Button size={size} variant="primary" loading={message.isPending} onClick={() => message.mutate()}>
          <MessageSquare /> Message
        </Button>
      )}
    </>
  );
}
