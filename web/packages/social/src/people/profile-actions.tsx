// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Check, Clock, MessageSquare, UserPlus } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '../ui/button';
import type { Profile } from '../api';
import { useChat } from '../chat/context';
import { toastFailure } from '../errors';
import { useSocial } from '../host';
import { socialKeys } from '../queries';
import { useText } from '../text';

/**
 * What you can do about someone from their profile or its card: ask to be friends (or accept
 * their request), start a conversation, block or unblock. Each refreshes what it changed.
 */
export function useProfileActions(profile: Profile | undefined) {
  const text = useText();
  const { api } = useSocial();
  const queryClient = useQueryClient();
  const chat = useChat();
  const refresh = () => {
    void queryClient.invalidateQueries({ queryKey: socialKeys.profiles });
    void queryClient.invalidateQueries({ queryKey: socialKeys.friends });
  };
  const request = useMutation({
    mutationFn: () =>
      profile!.relation?.friend === 'incoming'
        ? api.acceptFriend(profile!.id).then(() => ({ status: 'friends' as const }))
        : api.requestFriend(profile!.username),
    onSuccess: (result) => {
      toast.success(text(result.status === 'friends' ? 'friends.friendsNow' : 'friends.requestSentTo', { name: profile!.nickname }));
      refresh();
    },
    onError: toastFailure(text),
  });
  const remove = useMutation({
    mutationFn: () => api.removeFriend(profile!.id),
    onSuccess: refresh,
    onError: toastFailure(text),
  });
  const block = useMutation({
    mutationFn: (on: boolean) => (on ? api.blockPerson(profile!.id) : api.unblockPerson(profile!.id)),
    onSuccess: (_, on) => {
      toast.success(text(on ? 'people.blocked' : 'people.unblocked', { name: profile!.nickname }));
      refresh();
    },
    onError: toastFailure(text),
  });
  const message = useMutation({
    mutationFn: () => api.startDirect(profile!.id),
    onSuccess: (conversation) => chat.show(conversation.id),
    onError: toastFailure(text),
  });
  return { request, remove, block, message };
}

/** The friend and message buttons, as the profile and its card show them. */
export function ProfileButtons({ profile, size = 'md' }: { profile: Profile; size?: 'sm' | 'md' }) {
  const text = useText();
  const { request, message } = useProfileActions(profile);
  const relation = profile.relation;
  if (!relation || relation.me) return null;
  return (
    <>
      {relation.friend === 'friends' ? (
        <Button size={size} variant="ghost" disabled className="disabled:opacity-100">
          <Check /> {text('people.friends')}
        </Button>
      ) : relation.friend === 'outgoing' ? (
        <Button size={size} variant="ghost" disabled className="disabled:opacity-100">
          <Clock /> {text('people.requestSent')}
        </Button>
      ) : (
        relation.can_request && (
          <Button size={size} variant={relation.can_message ? 'secondary' : 'primary'} loading={request.isPending} onClick={() => request.mutate()}>
            {relation.friend === 'incoming' ? <Check /> : <UserPlus />}
            {relation.friend === 'incoming' ? text('people.acceptRequest') : text('people.addFriend')}
          </Button>
        )
      )}
      {relation.can_message && (
        <Button size={size} variant="primary" loading={message.isPending} onClick={() => message.mutate()}>
          <MessageSquare /> {text('friends.message')}
        </Button>
      )}
    </>
  );
}
