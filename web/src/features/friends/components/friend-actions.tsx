// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { Ellipsis, Flag, MessageSquare, ShieldBan, UserMinus, Users } from 'lucide-react';
import { useNavigate } from 'react-router';
import { Menu, MenuItem, MenuSeparator } from '@/ui/menu';
import { Spinner } from '@/ui/spinner';
import { classNames } from '@/lib/class-names';
import { toastFailure } from '@/lib/feedback';
import { startDirect, useChat } from '@/features/chat';
import type { Friend } from '../api';
import { iconButton } from './rows';

/** A friend's buttons: message them, and a menu to view, remove, block or report them. */
export function FriendActions({ friend, onRemove, onBlock, onReport }: { friend: Friend; onRemove: () => void; onBlock: () => void; onReport: () => void }) {
  const chat = useChat();
  const navigate = useNavigate();
  const messages = chat.status === 'ready' || chat.status === 'connecting';
  const direct = chat.conversations.find((conversation) => conversation.kind === 'direct' && conversation.members.some((member) => member.id === friend.id));
  const message = useMutation({
    mutationFn: (user: string) => {
      const known = chat.conversations.find((conversation) => conversation.kind === 'direct' && conversation.members.some((member) => member.id === user));
      return known ? Promise.resolve({ id: known.id }) : startDirect(user);
    },
    onSuccess: (conversation) => chat.show(conversation.id),
    onError: toastFailure,
  });
  return (
    <>
      {messages && (
        <button className={classNames(iconButton, 'relative')} aria-label={`Message ${friend.nickname}`} title="Message" disabled={message.isPending} onClick={() => message.mutate(friend.id)}>
          {message.isPending ? <Spinner className="size-3.5" /> : <MessageSquare />}
          {!!direct?.unread && <span aria-hidden className="absolute top-1 right-1 size-2 rounded-full bg-accent ring-2 ring-page" />}
        </button>
      )}
      <Menu
        align="end"
        trigger={
          <button
            className={classNames(iconButton, 'opacity-0 group-hover/row:opacity-100 group-focus-within/row:opacity-100 focus-visible:opacity-100 data-[popup-open]:opacity-100 [@media(hover:none)]:opacity-100')}
            aria-label={`Actions for ${friend.nickname}`}
          >
            <Ellipsis />
          </button>
        }
      >
        <MenuItem onClick={() => navigate(`/u/${friend.username}`)}>
          <Users className="size-4 text-fg-3" /> View profile
        </MenuItem>
        <MenuSeparator />
        <MenuItem onClick={onRemove}>
          <UserMinus className="size-4 text-fg-3" /> Remove friend
        </MenuItem>
        <MenuItem onClick={onBlock}>
          <ShieldBan className="size-4 text-fg-3" /> Block
        </MenuItem>
        <MenuSeparator />
        <MenuItem danger onClick={onReport}>
          <Flag className="size-4" /> Report
        </MenuItem>
      </Menu>
    </>
  );
}
