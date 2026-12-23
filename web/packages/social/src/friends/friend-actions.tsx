// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { Ellipsis, Flag, MessageSquare, Play, ShieldBan, UserMinus, Users } from 'lucide-react';
import { Menu, MenuItem, MenuSeparator } from '../ui/menu';
import { Spinner } from '../ui/spinner';
import { classNames } from '../lib/class-names';
import type { Friend } from '../api';
import { useChat } from '../chat/context';
import { toastFailure } from '../errors';
import { useSocial } from '../host';
import { useText } from '../text';
import { iconButton } from './rows';

/** Joins the server a friend plays on, where the host can. */
function JoinButton({ friend }: { friend: Friend }) {
  const text = useText();
  const { joinFriend } = useSocial();
  const join = useMutation({ mutationFn: async () => joinFriend?.(friend) });
  if (!joinFriend || !friend.server) return null;
  const label = text('friends.join', { server: friend.server.name });
  return (
    <button className={classNames(iconButton, 'text-accent-fg! hover:text-accent-fg!')} aria-label={label} title={label} disabled={join.isPending} onClick={() => join.mutate()}>
      {join.isPending ? <Spinner className="size-3.5" /> : <Play className="fill-current" />}
    </button>
  );
}

/** A friend's buttons: message them, and a menu to view, remove, block or report them. */
export function FriendActions({ friend, onRemove, onBlock, onReport }: { friend: Friend; onRemove: () => void; onBlock: () => void; onReport: () => void }) {
  const text = useText();
  const { api, open } = useSocial();
  const chat = useChat();
  const messages = chat.status === 'ready' || chat.status === 'connecting';
  const direct = chat.conversations.find((conversation) => conversation.kind === 'direct' && conversation.members.some((member) => member.id === friend.id));
  const message = useMutation({
    mutationFn: (user: string) => {
      const known = chat.conversations.find((conversation) => conversation.kind === 'direct' && conversation.members.some((member) => member.id === user));
      return known ? Promise.resolve({ id: known.id }) : api.startDirect(user);
    },
    onSuccess: (conversation) => chat.show(conversation.id),
    onError: toastFailure(text),
  });
  return (
    <>
      <JoinButton friend={friend} />
      {messages && (
        <button className={classNames(iconButton, 'relative')} aria-label={text('friends.messagePerson', { name: friend.nickname })} title={text('friends.message')} disabled={message.isPending} onClick={() => message.mutate(friend.id)}>
          {message.isPending ? <Spinner className="size-3.5" /> : <MessageSquare />}
          {!!direct?.unread && <span aria-hidden className="absolute top-1 end-1 size-2 rounded-full bg-accent ring-2 ring-page" />}
        </button>
      )}
      <Menu
        align="end"
        trigger={
          <button
            className={classNames(iconButton, 'opacity-0 group-hover/row:opacity-100 group-focus-within/row:opacity-100 focus-visible:opacity-100 data-[popup-open]:opacity-100 [@media(hover:none)]:opacity-100')}
            aria-label={text('friends.actionsFor', { name: friend.nickname })}
          >
            <Ellipsis />
          </button>
        }
      >
        <MenuItem onClick={() => open({ kind: 'profile', user: friend.username })}>
          <Users className="size-4 text-fg-3" /> {text('friends.viewProfile')}
        </MenuItem>
        <MenuSeparator />
        <MenuItem onClick={onRemove}>
          <UserMinus className="size-4 text-fg-3" /> {text('friends.remove')}
        </MenuItem>
        <MenuItem onClick={onBlock}>
          <ShieldBan className="size-4 text-fg-3" /> {text('friends.block')}
        </MenuItem>
        <MenuSeparator />
        <MenuItem danger onClick={onReport}>
          <Flag className="size-4" /> {text('friends.report')}
        </MenuItem>
      </Menu>
    </>
  );
}
