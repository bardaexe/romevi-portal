// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Users } from 'lucide-react';
import { useState } from 'react';
import { Confirm } from '@/ui/dialog';
import { classNames } from '@/lib/class-names';
import { title, useChat } from '@/features/chat';
import { NewGroup, Thread } from '@/features/chat/ui';
import { ReportDialog, type ReportKind } from '@/features/reports';
import { friendKeys, useFriends, type Friend, type Friends, type Person } from '../api';
import { AddFriend } from './add-friend';
import { FriendActions } from './friend-actions';
import { ListHeader } from './list-header';
import { GroupRow, Label, Row, Where } from './rows';
import { ACTIONS, Blocked, Requests, Sent, type Act } from './sections';

/*
 * The friends list: the rows are the sidebar's profile row (avatar, name, a quiet line under it),
 * one per friend. The line is the server they play on, when they play on one. Friends playing
 * come first. Requests to you sit on top, then your groups; the ones you sent and the people you
 * blocked below. Messages live here too: a friend's message button, or a group, opens the
 * conversation in the panel's place, and its back arrow returns to the list.
 */

type Pending = { kind: 'remove' | 'block'; person: Person } | null;

/** Whether a person matches the search: their nickname or username contains it. */
function matching<T extends Person>(people: T[], query: string): T[] {
  const searchText = query.trim().replace(/^@/, '').toLowerCase();
  if (!searchText) return people;
  return people.filter((person) => person.nickname.toLowerCase().includes(searchText) || person.username.toLowerCase().includes(searchText));
}

/** The friends list. In a sheet, `onClose` adds a close button beside the title. */
export function FriendsPanel({ className, onClose }: { className?: string; onClose?: () => void }) {
  const chat = useChat();
  if (chat.shown) {
    return (
      <div className={classNames('flex min-h-0 flex-col', className)}>
        <Thread key={chat.shown} id={chat.shown} onBack={() => chat.show(null)} />
      </div>
    );
  }
  return <FriendsList className={className} onClose={onClose} />;
}

function FriendsList({ className, onClose }: { className?: string; onClose?: () => void }) {
  const chat = useChat();
  const [grouping, setGrouping] = useState(false);
  const friends = useFriends();
  const queryClient = useQueryClient();
  const [adding, setAdding] = useState(false);
  const [pending, setPending] = useState<Pending>(null);
  const [reporting, setReporting] = useState<{ kind: ReportKind; id: string; name: string } | null>(null);
  const [query, setQuery] = useState('');

  const act = useMutation({
    mutationFn: ({ action, id }: Act) => ACTIONS[action](id),
    onSuccess: () => {
      setPending(null);
      void queryClient.invalidateQueries({ queryKey: friendKeys.friends });
    },
  });
  const busy = (action: Act['action'], id: string) => act.isPending && act.variables?.action === action && act.variables.id === id;
  const acting = { act: act.mutate, busy };

  const all: Friends | undefined = friends.data;
  const searching = query.trim().replace(/^@/, '') !== '';
  // The search narrows every section; blocked people show while it is on, so they can be found.
  const data: Friends | undefined = all && {
    friends: matching(all.friends, query),
    incoming: matching(all.incoming, query),
    outgoing: matching(all.outgoing, query),
    blocked: matching(all.blocked, query),
  };
  const everyone = all ? all.friends.length + all.incoming.length + all.outgoing.length + all.blocked.length : 0;
  const found = data ? data.friends.length + data.incoming.length + data.outgoing.length + data.blocked.length : 0;
  const playing = data?.friends.filter((friend) => friend.playing) ?? [];
  // Online first; the list keeps its order (by name) within each.
  const resting = (data?.friends.filter((friend) => !friend.playing) ?? []).sort((a, b) => Number(b.online) - Number(a.online));

  const groups = chat.conversations.filter((group) => group.kind === 'group' && (!searching || title(group, chat.me).toLowerCase().includes(query.trim().toLowerCase())));

  const actions = (friend: Friend) => (
    <FriendActions friend={friend} onRemove={() => setPending({ kind: 'remove', person: friend })} onBlock={() => setPending({ kind: 'block', person: friend })} onReport={() => setReporting({ kind: 'player', id: friend.id, name: friend.nickname })} />
  );

  return (
    <div className={classNames('flex min-h-0 flex-col', className)}>
      <ListHeader
        canGroup={chat.status === 'ready'}
        onGroup={() => setGrouping(true)}
        adding={adding}
        onAdding={() => setAdding((previous) => !previous)}
        onClose={onClose}
        search={everyone > 0}
        query={query}
        onQuery={setQuery}
      />
      <AddFriend open={adding} onClose={() => setAdding(false)} />

      <div className="min-h-0 flex-1 overflow-y-auto pb-4">
        {friends.isPending ? (
          <div className="flex flex-col gap-1 px-[14px] pt-5" aria-busy="true" aria-label="Loading friends">
            {[0, 1, 2].map((i) => (
              <div key={i} className="flex h-[44px] items-center gap-3 px-1">
                <div className="size-8 animate-pulse rounded-md bg-fill-2 motion-reduce:animate-none" />
                <div className="h-3 w-24 animate-pulse rounded bg-fill-2 motion-reduce:animate-none" />
              </div>
            ))}
          </div>
        ) : !data ? (
          <p className="px-[22px] pt-5 text-secondary text-fg-3">Your friends could not be loaded.</p>
        ) : (
          <>
            <Requests people={data.incoming} {...acting} />

            {groups.length > 0 && (
              <section aria-label="Groups">
                <Label count={groups.length}>Groups</Label>
                <ul>
                  {groups.map((group) => (
                    <GroupRow key={group.id} group={group} me={chat.me} onOpen={() => chat.show(group.id)} />
                  ))}
                </ul>
              </section>
            )}

            {playing.length > 0 && (
              <section aria-label="Playing now">
                <Label count={playing.length}>Playing</Label>
                <ul>
                  {playing.map((friend) => (
                    <Row key={friend.id} person={friend} online below={<Where friend={friend} />} actions={actions(friend)} />
                  ))}
                </ul>
              </section>
            )}

            {resting.length > 0 && (
              <section aria-label="Friends">
                <Label count={resting.length}>{playing.length ? 'Not playing' : 'Friends'}</Label>
                <ul>
                  {resting.map((friend) => (
                    <Row key={friend.id} person={friend} online={friend.online} dim={!friend.online} below={friend.online ? 'Online' : undefined} actions={actions(friend)} />
                  ))}
                </ul>
              </section>
            )}

            {searching && found === 0 && <p className="px-[22px] pt-5 text-secondary text-fg-3">No one matches “{query.trim()}”.</p>}

            {!searching && data.friends.length === 0 && data.incoming.length === 0 && (
              <div className="flex flex-col items-start gap-1 px-[22px] pt-5">
                <Users className="mb-2 size-6 text-fg-4" strokeWidth={1.5} aria-hidden />
                <p className="text-body font-medium text-fg">No friends yet</p>
                <p className="text-secondary text-fg-3">Add someone by their username to see which server they play on.</p>
              </div>
            )}

            <Sent people={data.outgoing} {...acting} />
            <Blocked people={data.blocked} searching={searching} {...acting} />
          </>
        )}
      </div>

      <Confirm
        open={pending?.kind === 'remove'}
        onOpenChange={(isOpen) => !isOpen && setPending(null)}
        title={`Remove ${pending?.person.nickname ?? ''}?`}
        description="You stop seeing where each other plays. Either of you can send a new request later."
        confirmLabel="Remove friend"
        loading={act.isPending}
        onConfirm={() => pending && act.mutate({ action: 'remove', id: pending.person.id })}
      />
      <Confirm
        open={pending?.kind === 'block'}
        onOpenChange={(isOpen) => !isOpen && setPending(null)}
        title={`Block ${pending?.person.nickname ?? ''}?`}
        description="You stop being friends, and neither of you can send the other a request. They are not told. You can unblock them from the bottom of this list."
        confirmLabel="Block"
        loading={act.isPending}
        onConfirm={() => pending && act.mutate({ action: 'block', id: pending.person.id })}
      />
      <ReportDialog target={reporting} onClose={() => setReporting(null)} />
      <NewGroup open={grouping} onClose={() => setGrouping(false)} />
    </div>
  );
}
