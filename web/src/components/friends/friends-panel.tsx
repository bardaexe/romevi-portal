// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Check, ChevronDown, Ellipsis, Flag, Gamepad2, MessageSquare, MessageSquarePlus, Search, ShieldBan, UserMinus, UserPlus, Users, X } from 'lucide-react';
import { useRef, useState, type ReactNode } from 'react';
import { Link, useNavigate } from 'react-router';
import { UserName } from '@/components/users/user-name';
import { toast } from 'sonner';
import { ReportDialog, type ReportKind } from '@/components/report-dialog';
import { Avatar } from '@/components/ui/avatar';
import { Confirm } from '@/components/ui/dialog';
import { Menu, MenuItem, MenuSeparator } from '@/components/ui/menu';
import { ServerIcon } from '@/components/ui/picture';
import { Spinner } from '@/components/ui/spinner';
import { api, ApiError } from '@/lib/api';
import { title, useChat, type Conversation } from '@/lib/chat';
import { cn } from '@/lib/cn';
import { keys, useFriends } from '@/lib/queries';
import type { Friend, Friends, Person } from '@/lib/types';
import { NewGroup, Thread } from './chat';

/*
 * The friends list: the rows are the sidebar's profile row (avatar, name, a quiet line under it),
 * one per friend. The line is the server they play on, when they play on one. Friends playing
 * come first. Requests to you sit on top, then your groups; the ones you sent and the people you
 * blocked below. Messages live here too: a friend's message button, or a group, opens the
 * conversation in the panel's place, and its back arrow returns to the list.
 */

const iconButton =
  'pressable grid size-7 shrink-0 cursor-pointer place-items-center rounded-md text-fg-3 hover:bg-fill-3 hover:text-fg disabled:pointer-events-none disabled:opacity-45 pointer-coarse:size-10 [&_svg]:size-3.5';

function Label({ children, count }: { children: ReactNode; count?: number }) {
  return (
    <div className="flex items-baseline gap-1.5 pt-5 pb-1.5 pl-[22px] text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">
      {children}
      {count !== undefined && <span className="tabular-nums tracking-normal">{count}</span>}
    </div>
  );
}

/** One person: the sidebar profile row, with actions at its end. */
function Row({ person, below, actions, dim, online }: { person: Person; below?: ReactNode; actions?: ReactNode; dim?: boolean; online?: boolean }) {
  return (
    <li className="group/row relative flex h-[52px] items-center gap-3 pr-[14px] pl-4">
      <span aria-hidden className="absolute inset-y-[4px] right-[10px] left-[10px] rounded-lg transition-colors duration-150 group-hover/row:bg-fill-1 group-focus-within/row:bg-fill-1" />
      <span className="relative ml-[2px] shrink-0">
        <Avatar name={person.nickname} url={person.avatar_url} className={cn(dim && 'opacity-60')} />
        {online && <span role="img" aria-label="Online" className="absolute -right-[3px] -bottom-[3px] size-[11px] rounded-full bg-ok ring-[2.5px] ring-page" />}
      </span>
      <span className="relative min-w-0 flex-1">
        <UserName user={person.id} className={cn('block truncate text-body font-semibold', dim ? 'text-fg-2' : 'text-fg')}>
          {person.nickname}
        </UserName>
        <span className="block truncate text-[12px] leading-[16px] text-fg-3">{below ?? `@${person.username}`}</span>
      </span>
      {actions && <span className="relative flex shrink-0 items-center gap-0.5">{actions}</span>}
    </li>
  );
}

function Unread({ count }: { count: number }) {
  if (!count) return null;
  return (
    <span className="tabular-nums grid h-[18px] min-w-[18px] place-items-center rounded-full bg-accent px-1.5 text-[11px] font-semibold text-white" aria-label={`${count} unread`}>
      {count > 99 ? '99+' : count}
    </span>
  );
}

/** A group conversation: its name, what was said last, how much waits unread. */
function GroupRow({ c, me, onOpen }: { c: Conversation; me: string | null; onOpen: () => void }) {
  const last = c.last ? `${c.last.user.id === me ? 'You' : c.last.user.name}: ${c.last.text}` : `${c.members.length} ${c.members.length === 1 ? 'person' : 'people'}`;
  return (
    <li className="group/row relative flex h-[52px] items-center gap-3 pr-[14px] pl-4">
      <span aria-hidden className="absolute inset-y-[4px] right-[10px] left-[10px] rounded-lg transition-colors duration-150 group-hover/row:bg-fill-1 group-focus-within/row:bg-fill-1" />
      <span className="relative ml-[2px] grid size-8 shrink-0 place-items-center rounded-md bg-accent-soft text-accent-fg">
        <Users className="size-4" />
      </span>
      <button className="relative min-w-0 flex-1 cursor-pointer text-left after:absolute after:inset-[-10px] focus-visible:outline-none" onClick={onOpen}>
        <span className={cn('block truncate text-body font-semibold', c.unread ? 'text-fg' : 'text-fg-2')}>{title(c, me)}</span>
        <span className="block truncate text-[12px] leading-[16px] text-fg-3">{last}</span>
      </button>
      <span className="relative shrink-0">
        <Unread count={c.unread} />
      </span>
    </li>
  );
}

/** Where a friend plays: the server's icon and name, a link to its page. */
function Where({ friend }: { friend: Friend }) {
  if (friend.server) {
    return (
      <Link to={`/browse/${friend.server.id}`} className="inline-flex max-w-full items-center gap-1.5 text-fg-2 hover:text-fg">
        <ServerIcon name={friend.server.name} url={friend.server.icon_url} size="xs" />
        <span className="truncate">{friend.server.name}</span>
      </Link>
    );
  }
  if (friend.playing) {
    return (
      <span className="inline-flex items-center gap-1.5 text-fg-2">
        <Gamepad2 className="size-3.5 text-ok" aria-hidden /> On a private server
      </span>
    );
  }
  return null;
}

type Pending = { kind: 'remove' | 'block'; person: Person } | null;

/** Whether a person matches the search: their nickname or username contains it. */
function matching<T extends Person>(people: T[], query: string): T[] {
  const q = query.trim().replace(/^@/, '').toLowerCase();
  if (!q) return people;
  return people.filter((p) => p.nickname.toLowerCase().includes(q) || p.username.toLowerCase().includes(q));
}

/** The friends list. In a sheet, `onClose` adds a close button beside the title. */
export function FriendsPanel({ className, onClose }: { className?: string; onClose?: () => void }) {
  const chat = useChat();
  if (chat.shown) {
    return (
      <div className={cn('flex min-h-0 flex-col', className)}>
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
  const [username, setUsername] = useState('');
  const [addError, setAddError] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending>(null);
  const [reporting, setReporting] = useState<{ kind: ReportKind; id: string; name: string } | null>(null);
  const [showBlocked, setShowBlocked] = useState(false);
  const [query, setQuery] = useState('');
  const input = useRef<HTMLInputElement>(null);

  const refresh = () => queryClient.invalidateQueries({ queryKey: keys.friends });
  const add = useMutation({
    mutationFn: (name: string) => api.post<{ status: 'requested' | 'friends' }>('/friends/requests', { username: name }),
    onSuccess: (r, name) => {
      toast.success(r.status === 'friends' ? `You and @${name.replace(/^@/, '')} are friends now.` : `Friend request sent to @${name.replace(/^@/, '')}.`);
      setUsername('');
      setAdding(false);
      refresh();
    },
    onError: (e) => setAddError(e instanceof ApiError ? sentence(e.message) : 'That did not work. Try again.'),
  });
  const act = useMutation({
    mutationFn: ({ method, path }: { method: 'post' | 'delete' | 'put'; path: string }) =>
      method === 'post' ? api.post(path) : method === 'put' ? api.put(path, {}) : api.delete(path),
    onSuccess: () => {
      setPending(null);
      refresh();
    },
  });
  const busy = (path: string) => act.isPending && act.variables?.path === path;
  const navigate = useNavigate();
  const messages = chat.status === 'ready' || chat.status === 'connecting';
  const direct = (f: Person) => chat.conversations.find((c) => c.kind === 'direct' && c.members.some((m) => m.id === f.id));
  const message = useMutation({
    mutationFn: (user: string) => {
      const known = chat.conversations.find((c) => c.kind === 'direct' && c.members.some((m) => m.id === user));
      return known ? Promise.resolve({ id: known.id }) : api.post<{ id: string }>('/chat/direct', { user });
    },
    onSuccess: (r) => chat.show(r.id),
    onError: (e) => toast.error(e instanceof ApiError ? sentence(e.message) : 'That did not work. Try again.'),
  });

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
  const playing = data?.friends.filter((f) => f.playing) ?? [];
  // Online first; the list keeps its order (by name) within each.
  const resting = (data?.friends.filter((f) => !f.playing) ?? []).sort((a, b) => Number(b.online) - Number(a.online));

  const groups = chat.conversations.filter((c) => c.kind === 'group' && (!searching || title(c, chat.me).toLowerCase().includes(query.trim().toLowerCase())));

  const friendActions = (f: Friend) => (
    <>
      {messages && (
        <button className={cn(iconButton, 'relative')} aria-label={`Message ${f.nickname}`} title="Message" disabled={message.isPending && message.variables === f.id} onClick={() => message.mutate(f.id)}>
          {message.isPending && message.variables === f.id ? <Spinner className="size-3.5" /> : <MessageSquare />}
          {!!direct(f)?.unread && <span aria-hidden className="absolute top-1 right-1 size-2 rounded-full bg-accent ring-2 ring-page" />}
        </button>
      )}
      {friendMenu(f)}
    </>
  );

  const friendMenu = (f: Friend) => (
    <Menu
      align="end"
      trigger={
        <button
          className={cn(iconButton, 'opacity-0 group-hover/row:opacity-100 group-focus-within/row:opacity-100 focus-visible:opacity-100 data-[popup-open]:opacity-100 [@media(hover:none)]:opacity-100')}
          aria-label={`Actions for ${f.nickname}`}
        >
          <Ellipsis />
        </button>
      }
    >
      <MenuItem onClick={() => navigate(`/u/${f.username}`)}>
        <Users className="size-4 text-fg-3" /> View profile
      </MenuItem>
      <MenuSeparator />
      <MenuItem onClick={() => setPending({ kind: 'remove', person: f })}>
        <UserMinus className="size-4 text-fg-3" /> Remove friend
      </MenuItem>
      <MenuItem onClick={() => setPending({ kind: 'block', person: f })}>
        <ShieldBan className="size-4 text-fg-3" /> Block
      </MenuItem>
      <MenuSeparator />
      <MenuItem danger onClick={() => setReporting({ kind: 'player', id: f.id, name: f.nickname })}>
        <Flag className="size-4" /> Report
      </MenuItem>
    </Menu>
  );

  return (
    <div className={cn('flex min-h-0 flex-col', className)}>
      <div className="flex shrink-0 items-center justify-between gap-1 pt-[18px] pr-[14px] pl-[22px]">
        <h2 className="text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase">Friends</h2>
        <span className="flex-1" />
        {chat.status === 'ready' && (
          <button className={cn(iconButton, 'size-8 [&_svg]:size-4')} aria-label="New group" title="New group" onClick={() => setGrouping(true)}>
            <MessageSquarePlus />
          </button>
        )}
        <button
          className={cn(iconButton, 'size-8 [&_svg]:size-4', adding && 'bg-fill-2 text-fg')}
          aria-label="Add a friend"
          aria-expanded={adding}
          onClick={() => {
            setAdding((a) => !a);
            setAddError(null);
            requestAnimationFrame(() => input.current?.focus());
          }}
        >
          <UserPlus />
        </button>
        {onClose && (
          <button className={cn(iconButton, 'size-8 [&_svg]:size-4')} aria-label="Close friends" onClick={onClose}>
            <X />
          </button>
        )}
      </div>

      {everyone > 0 && (
        <div className="px-[14px] pt-3">
          <div className="relative">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-fg-4" aria-hidden />
            <input
              type="search"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Escape' && query) {
                  e.stopPropagation();
                  setQuery('');
                }
              }}
              placeholder="Search friends"
              aria-label="Search friends"
              autoComplete="off"
              spellCheck={false}
              className="h-8 w-full rounded-md border border-transparent bg-fill-1 pr-2.5 pl-8 text-secondary text-fg placeholder:text-fg-4 transition-colors duration-150 hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
            />
          </div>
        </div>
      )}

      {adding && (
        <form
          className="px-[14px] pt-3"
          onSubmit={(e) => {
            e.preventDefault();
            const name = username.trim();
            if (name) add.mutate(name);
          }}
        >
          <div className="flex items-center gap-1 rounded-md border border-line bg-fill-1 py-0.5 pr-0.5 pl-2.5 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
            <span className="text-body text-fg-4">@</span>
            <input
              ref={input}
              value={username}
              onChange={(e) => {
                setUsername(e.target.value);
                setAddError(null);
              }}
              onKeyDown={(e) => {
                if (e.key === 'Escape') setAdding(false);
              }}
              placeholder="username"
              aria-label="Username to add"
              aria-invalid={addError ? true : undefined}
              maxLength={21}
              autoComplete="off"
              spellCheck={false}
              className="h-8 min-w-0 flex-1 bg-transparent text-body text-fg placeholder:text-fg-4 focus:outline-none"
            />
            <button type="submit" className={cn(iconButton, 'text-accent-fg')} disabled={!username.trim() || add.isPending} aria-label="Send friend request">
              {add.isPending ? <Spinner className="size-3.5" /> : <UserPlus />}
            </button>
          </div>
          <p className={cn('pt-1.5 pl-0.5 text-caption', addError ? 'text-bad' : 'text-fg-4')}>{addError ?? 'Their username, as on their profile.'}</p>
        </form>
      )}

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
            {data.incoming.length > 0 && (
              <section aria-label="Friend requests">
                <Label count={data.incoming.length}>Requests</Label>
                <ul>
                  {data.incoming.map((p) => (
                    <Row
                      key={p.id}
                      person={p}
                      below="Wants to be friends"
                      actions={
                        <>
                          <button className={cn(iconButton, 'text-ok hover:text-ok')} aria-label={`Accept ${p.nickname}`} disabled={busy(`/friends/${p.id}/accept`)} onClick={() => act.mutate({ method: 'post', path: `/friends/${p.id}/accept` })}>
                            <Check />
                          </button>
                          <button className={iconButton} aria-label={`Decline ${p.nickname}`} disabled={busy(`/friends/${p.id}`)} onClick={() => act.mutate({ method: 'delete', path: `/friends/${p.id}` })}>
                            <X />
                          </button>
                        </>
                      }
                    />
                  ))}
                </ul>
              </section>
            )}

            {groups.length > 0 && (
              <section aria-label="Groups">
                <Label count={groups.length}>Groups</Label>
                <ul>
                  {groups.map((c) => (
                    <GroupRow key={c.id} c={c} me={chat.me} onOpen={() => chat.show(c.id)} />
                  ))}
                </ul>
              </section>
            )}

            {playing.length > 0 && (
              <section aria-label="Playing now">
                <Label count={playing.length}>Playing</Label>
                <ul>
                  {playing.map((f) => (
                    <Row key={f.id} person={f} online below={<Where friend={f} />} actions={friendActions(f)} />
                  ))}
                </ul>
              </section>
            )}

            {resting.length > 0 && (
              <section aria-label="Friends">
                <Label count={resting.length}>{playing.length ? 'Not playing' : 'Friends'}</Label>
                <ul>
                  {resting.map((f) => (
                    <Row key={f.id} person={f} online={f.online} dim={!f.online} below={f.online ? 'Online' : undefined} actions={friendActions(f)} />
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

            {data.outgoing.length > 0 && (
              <section aria-label="Requests you sent">
                <Label count={data.outgoing.length}>Sent</Label>
                <ul>
                  {data.outgoing.map((p) => (
                    <Row
                      key={p.id}
                      person={p}
                      dim
                      below="Request sent"
                      actions={
                        <button className={iconButton} aria-label={`Cancel the request to ${p.nickname}`} disabled={busy(`/friends/${p.id}`)} onClick={() => act.mutate({ method: 'delete', path: `/friends/${p.id}` })}>
                          <X />
                        </button>
                      }
                    />
                  ))}
                </ul>
              </section>
            )}

            {data.blocked.length > 0 && (
              <section aria-label="Blocked">
                <button
                  className="flex w-full cursor-pointer items-center gap-1.5 pt-5 pb-1.5 pl-[22px] text-[11px] leading-[16px] font-semibold tracking-[0.12em] text-fg-4 uppercase hover:text-fg-3"
                  aria-expanded={showBlocked || searching}
                  onClick={() => setShowBlocked((s) => !s)}
                >
                  Blocked <span className="tabular-nums tracking-normal">{data.blocked.length}</span>
                  <ChevronDown className={cn('size-3 transition-transform duration-200 ease-out', (showBlocked || searching) && 'rotate-180')} />
                </button>
                {(showBlocked || searching) && (
                  <ul>
                    {data.blocked.map((p) => (
                      <Row
                        key={p.id}
                        person={p}
                        dim
                        actions={
                          <button
                            className="pressable h-7 cursor-pointer rounded-md px-2 text-caption text-fg-3 hover:bg-fill-3 hover:text-fg"
                            disabled={busy(`/friends/${p.id}/block`)}
                            onClick={() => act.mutate({ method: 'delete', path: `/friends/${p.id}/block` })}
                          >
                            Unblock
                          </button>
                        }
                      />
                    ))}
                  </ul>
                )}
              </section>
            )}
          </>
        )}
      </div>

      <Confirm
        open={pending?.kind === 'remove'}
        onOpenChange={(o) => !o && setPending(null)}
        title={`Remove ${pending?.person.nickname ?? ''}?`}
        description="You stop seeing where each other plays. Either of you can send a new request later."
        confirmLabel="Remove friend"
        loading={act.isPending}
        onConfirm={() => pending && act.mutate({ method: 'delete', path: `/friends/${pending.person.id}` })}
      />
      <Confirm
        open={pending?.kind === 'block'}
        onOpenChange={(o) => !o && setPending(null)}
        title={`Block ${pending?.person.nickname ?? ''}?`}
        description="You stop being friends, and neither of you can send the other a request. They are not told. You can unblock them from the bottom of this list."
        confirmLabel="Block"
        loading={act.isPending}
        onConfirm={() => pending && act.mutate({ method: 'put', path: `/friends/${pending.person.id}/block` })}
      />
      <ReportDialog target={reporting} onClose={() => setReporting(null)} />
      <NewGroup open={grouping} onClose={() => setGrouping(false)} />
    </div>
  );
}

/** The API's messages are lowercase phrases; shown on their own, they read as sentences. */
function sentence(message: string) {
  const text = message.charAt(0).toUpperCase() + message.slice(1);
  return /[.!?]$/.test(text) ? text : `${text}.`;
}

/** How many requests wait for an answer: for the friends button's dot. */
export function useIncomingCount() {
  return useFriends().data?.incoming.length ?? 0;
}
