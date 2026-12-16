// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Check, Clock, MessageSquare, UserPlus } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { toastFailure } from '@/lib/feedback';
import { startDirect, useChat } from '@/features/chat';
import { acceptFriend, block as blockPerson, friendKeys, removeFriend, requestFriend, unblock } from '@/features/friends';
import { profileKeys, type Profile } from '../api';

/**
 * What you can do about someone from their profile or its card: ask to be friends (or accept
 * their request), start a conversation, block or unblock. Each refreshes what it changed.
 */
export function useProfileActions(profile: Profile | undefined) {
  const queryClient = useQueryClient();
  const chat = useChat();
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: profileKeys.all });
    void queryClient.invalidateQueries({ queryKey: friendKeys.friends });
  };
  const request = useMutation({
    mutationFn: () =>
      profile!.relation?.friend === 'incoming'
        ? acceptFriend(profile!.id).then(() => ({ status: 'friends' as const }))
        : requestFriend(profile!.username),
    onSuccess: (result) => {
      toast.success(result.status === 'friends' ? `You and ${profile!.nickname} are friends now.` : `Friend request sent to ${profile!.nickname}.`);
      refresh();
    },
    onError: toastFailure,
  });
  const remove = useMutation({
    mutationFn: () => removeFriend(profile!.id),
    onSuccess: refresh,
    onError: toastFailure,
  });
  const block = useMutation({
    mutationFn: (on: boolean) => (on ? blockPerson(profile!.id) : unblock(profile!.id)),
    onSuccess: (_, on) => {
      toast.success(on ? `${profile!.nickname} is blocked.` : `${profile!.nickname} is unblocked.`);
      refresh();
    },
    onError: toastFailure,
  });
  const message = useMutation({
    mutationFn: () => startDirect(profile!.id),
    onSuccess: (conversation) => chat.show(conversation.id),
    onError: toastFailure,
  });
  return { request, remove, block, message };
}

/** The friend and message buttons, as the profile and its card show them. */
export function ProfileButtons({ profile, size = 'md' }: { profile: Profile; size?: 'sm' | 'md' }) {
  const { request, message } = useProfileActions(profile);
  const relation = profile.relation;
  if (!relation || relation.me) return null;
  return (
    <>
      {relation.friend === 'friends' ? (
        <Button size={size} variant="ghost" disabled className="disabled:opacity-100">
          <Check /> Friends
        </Button>
      ) : relation.friend === 'outgoing' ? (
        <Button size={size} variant="ghost" disabled className="disabled:opacity-100">
          <Clock /> Request sent
        </Button>
      ) : (
        relation.can_request && (
          <Button size={size} variant={relation.can_message ? 'secondary' : 'primary'} loading={request.isPending} onClick={() => request.mutate()}>
            {relation.friend === 'incoming' ? <Check /> : <UserPlus />}
            {relation.friend === 'incoming' ? 'Accept request' : 'Add friend'}
          </Button>
        )
      )}
      {relation.can_message && (
        <Button size={size} variant="primary" loading={message.isPending} onClick={() => message.mutate()}>
          <MessageSquare /> Message
        </Button>
      )}
    </>
  );
}
