// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Gamepad2, Users } from 'lucide-react';
import type { ReactNode } from 'react';
import { Avatar } from '../ui/avatar';
import { ServerIcon } from '../ui/server-icon';
import { classNames } from '../lib/class-names';
import type { Friend, Person } from '../api';
import { title, type Conversation } from '../chat/stream';
import { PlaceLink } from '../host';
import { UserName } from '../people/user-name';
import { useText } from '../text';

// The friends list's rows and section labels.

export const iconButton =
  'pressable grid size-7 shrink-0 cursor-pointer place-items-center rounded-md text-fg-3 hover:bg-fill-3 hover:text-fg disabled:pointer-events-none disabled:opacity-45 pointer-coarse:size-10 [&_svg]:size-3.5';

export function Label({ children, count }: { children: ReactNode; count?: number }) {
  return (
    <div className="flex items-baseline gap-1.5 pt-5 pb-1.5 ps-[22px] text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">
      {children}
      {count !== undefined && <span className="tabular-nums tracking-normal">{count}</span>}
    </div>
  );
}

/** One person: the sidebar profile row, with actions at its end. */
export function Row({ person, below, actions, dim, online }: { person: Person; below?: ReactNode; actions?: ReactNode; dim?: boolean; online?: boolean }) {
  const text = useText();
  return (
    <li className="group/row relative flex h-[52px] items-center gap-3 pe-[14px] ps-4">
      <span aria-hidden className="absolute inset-y-[4px] end-[10px] start-[10px] rounded-lg transition-colors duration-150 group-hover/row:bg-fill-1 group-focus-within/row:bg-fill-1" />
      <span className="relative ms-[2px] shrink-0">
        <Avatar name={person.nickname} url={person.avatar_url} className={classNames(dim && 'opacity-60')} />
        {online && <span role="img" aria-label={text('friends.online')} className="absolute -end-[3px] -bottom-[3px] size-[11px] rounded-full bg-ok ring-[2.5px] ring-page" />}
      </span>
      <span className="relative min-w-0 flex-1">
        <UserName user={person.id} className={classNames('block truncate text-body font-semibold', dim ? 'text-fg-2' : 'text-fg')}>
          {person.nickname}
        </UserName>
        <span className="block truncate text-[12px] leading-[16px] text-fg-3">{below ?? <bdi>@{person.username}</bdi>}</span>
      </span>
      {actions && <span className="relative flex shrink-0 items-center gap-0.5">{actions}</span>}
    </li>
  );
}

/** The most a count shows; past it, "99+". */
const COUNT_SHOWN_MAX = 99;

export function Unread({ count }: { count: number }) {
  const text = useText();
  if (!count) return null;
  return (
    <span className="tabular-nums grid h-[18px] min-w-[18px] place-items-center rounded-full bg-accent px-1.5 text-[11px] font-semibold text-white" aria-label={text('friends.unread', { count })}>
      {count > COUNT_SHOWN_MAX ? `${COUNT_SHOWN_MAX}+` : count}
    </span>
  );
}

/** A group conversation: its name, what was said last, how much waits unread. */
export function GroupRow({ group, me, onOpen }: { group: Conversation; me: string | null; onOpen: () => void }) {
  const text = useText();
  const last = group.last
    ? text('chat.said', { name: group.last.user.id === me ? text('person.you') : group.last.user.name || text('person.someone'), text: group.last.text })
    : text('chat.people', { count: group.members.length });
  return (
    <li className="group/row relative flex h-[52px] items-center gap-3 pe-[14px] ps-4">
      <span aria-hidden className="absolute inset-y-[4px] end-[10px] start-[10px] rounded-lg transition-colors duration-150 group-hover/row:bg-fill-1 group-focus-within/row:bg-fill-1" />
      <span className="relative ms-[2px] grid size-8 shrink-0 place-items-center rounded-md bg-accent-soft text-accent-fg">
        <Users className="size-4" />
      </span>
      <button className="relative min-w-0 flex-1 cursor-pointer text-start after:absolute after:inset-[-10px] focus-visible:outline-none" onClick={onOpen}>
        <span className={classNames('block truncate text-body font-semibold', group.unread ? 'text-fg' : 'text-fg-2')}>{title(group, me, text)}</span>
        <span className="block truncate text-[12px] leading-[16px] text-fg-3">{last}</span>
      </button>
      <span className="relative shrink-0">
        <Unread count={group.unread} />
      </span>
    </li>
  );
}

/** Where a friend plays: the server's icon and name, a link to its page. */
export function Where({ friend }: { friend: Friend }) {
  const text = useText();
  if (friend.server) {
    return (
      <PlaceLink place={{ kind: 'server', id: friend.server.id }} className="inline-flex max-w-full items-center gap-1.5 text-fg-2 hover:text-fg">
        <ServerIcon name={friend.server.name} url={friend.server.icon_url} size="xs" />
        <span className="truncate">{friend.server.name}</span>
      </PlaceLink>
    );
  }
  if (friend.playing) {
    return (
      <span className="inline-flex items-center gap-1.5 text-fg-2">
        <Gamepad2 className="size-3.5 text-ok" aria-hidden /> {text('friends.privateServer')}
      </span>
    );
  }
  return null;
}
