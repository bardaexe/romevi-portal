import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, LogOut, MessageSquare, MessagesSquare, Pencil, Plus, Search, SendHorizontal, Settings2, Trash2, UserMinus, UserPlus, Users } from 'lucide-react';
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { toast } from 'sonner';
import { sentence } from '@/components/users/profile-actions';
import { UserName } from '@/components/users/user-name';
import { Avatar } from '@/components/ui/avatar';
import { Button } from '@/components/ui/button';
import { Confirm, Dialog } from '@/components/ui/dialog';
import { Empty } from '@/components/ui/empty';
import { Field, Input } from '@/components/ui/input';
import { Menu, MenuItem } from '@/components/ui/menu';
import { Spinner } from '@/components/ui/spinner';
import { Checkbox } from '@/components/ui/switch';
import { api, ApiError } from '@/lib/api';
import { chatMessage, title, useChat, type ChatMessage, type ChatUser, type Conversation } from '@/lib/chat';
import { cn } from '@/lib/cn';
import { keys, useFriends } from '@/lib/queries';
import type { ConversationView, Person } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

/*
 * Messages: your conversations down the left, newest first, with what was said last and how much
 * waits unread; the open one on the right. Direct messages are with friends; a group's owner adds
 * friends to it. On a phone, one side at a time.
 */

const MAX_MESSAGE = 2000;
const PAGE = 50;

function failed(e: unknown) {
  toast.error(e instanceof ApiError ? sentence(e.message) : 'That did not work. Try again.');
}

function clock(iso: string) {
  const d = new Date(iso);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) return d.toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  if (now.getTime() - d.getTime() < 6 * 86_400_000) return d.toLocaleDateString(undefined, { weekday: 'short' });
  return d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}

function dayLabel(iso: string) {
  const d = new Date(iso);
  const today = new Date();
  const yesterday = new Date(today.getTime() - 86_400_000);
  if (d.toDateString() === today.toDateString()) return 'Today';
  if (d.toDateString() === yesterday.toDateString()) return 'Yesterday';
  return d.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: d.getFullYear() === today.getFullYear() ? undefined : 'numeric' });
}

export function MessagesPage() {
  const { id } = useParams();
  const chat = useChat();
  useTitle(chat.unread ? `Messages (${chat.unread})` : 'Messages');

  if (chat.status === 'off' || chat.status === 'error') {
    return (
      <div className="pt-16">
        <Empty icon={MessagesSquare} title={chat.status === 'off' ? 'Messages are not available yet' : 'Messages could not connect'}>
          {chat.status === 'off' ? 'They are being set up. Check back soon.' : 'Reload the page to try again.'}
        </Empty>
      </div>
    );
  }

  return (
    <div className="pt-8">
      <div className="grid h-[calc(100dvh-8.5rem)] min-h-[460px] overflow-hidden rounded-xl border border-line bg-ground/40 lg:h-[calc(100dvh-10rem)] lg:grid-cols-[320px_minmax(0,1fr)]">
        <aside className={cn('min-h-0 flex-col border-line lg:flex lg:border-r', id ? 'hidden' : 'flex')}>
          <List current={id} />
        </aside>
        <section className={cn('min-h-0 flex-col', id ? 'flex' : 'hidden lg:flex')}>
          {id ? (
            <Thread key={id} id={id} />
          ) : (
            <div className="grid flex-1 place-items-center p-8">
              <Empty icon={MessageSquare} title="Pick a conversation">
                Or start one with a friend.
              </Empty>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}

function ConversationAvatar({ c, me, className }: { c: Conversation; me: string | null; className?: string }) {
  if (c.kind === 'group') {
    return (
      <span className={cn('grid size-10 shrink-0 place-items-center rounded-lg bg-accent-soft text-accent-fg', className)}>
        <Users className="size-[18px]" />
      </span>
    );
  }
  const other = c.members.find((m) => m.id !== me);
  return <Avatar name={other?.name ?? '?'} url={other?.image ?? null} className={cn('size-10 rounded-lg', className)} />;
}

function List({ current }: { current?: string }) {
  const chat = useChat();
  const [query, setQuery] = useState('');
  const [making, setMaking] = useState<'direct' | 'group' | null>(null);
  const q = query.trim().toLowerCase();
  const shown = chat.conversations.filter((c) => !q || title(c, chat.me).toLowerCase().includes(q) || c.members.some((m) => m.name.toLowerCase().includes(q)));

  return (
    <>
      <div className="flex shrink-0 items-center justify-between gap-2 px-4 pt-4">
        <h1 className="font-display text-section font-semibold text-fg">Messages</h1>
        <Menu
          align="end"
          trigger={
            <Button size="icon-sm" variant="ghost" aria-label="New conversation">
              <Plus />
            </Button>
          }
        >
          <MenuItem onClick={() => setMaking('direct')}>
            <MessageSquare className="size-4 text-fg-3" /> Message a friend
          </MenuItem>
          <MenuItem onClick={() => setMaking('group')}>
            <Users className="size-4 text-fg-3" /> New group
          </MenuItem>
        </Menu>
      </div>
      <div className="px-4 pt-3 pb-2">
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-fg-4" aria-hidden />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search conversations"
            aria-label="Search conversations"
            className="h-8 w-full rounded-md border border-transparent bg-fill-1 pr-2.5 pl-8 text-secondary text-fg placeholder:text-fg-4 hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none [&::-webkit-search-cancel-button]:hidden"
          />
        </div>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
        {!chat.loaded ? (
          <div className="grid h-32 place-items-center text-accent">
            <Spinner className="size-4" />
          </div>
        ) : shown.length === 0 ? (
          <div className="flex flex-col items-start gap-1 px-3 pt-4">
            <p className="text-body font-medium text-fg">{q ? 'Nothing matches' : 'No conversations yet'}</p>
            {!q && <p className="text-secondary text-fg-3">Message a friend, or start a group with a few of them.</p>}
          </div>
        ) : (
          <ul className="flex flex-col gap-0.5">
            {shown.map((c) => {
              const last = c.last;
              const preview = last ? `${last.user.id === chat.me ? 'You: ' : c.kind === 'group' ? `${last.user.name}: ` : ''}${last.text}` : c.kind === 'group' ? 'Group created' : 'Say hello';
              return (
                <li key={c.id}>
                  <Link
                    to={`/messages/${c.id}`}
                    aria-current={c.id === current ? 'page' : undefined}
                    className={cn('flex items-center gap-3 rounded-lg px-2.5 py-2 transition-colors duration-150', c.id === current ? 'bg-fill-2' : 'hover:bg-fill-1')}
                  >
                    <ConversationAvatar c={c} me={chat.me} />
                    <span className="min-w-0 flex-1">
                      <span className="flex items-baseline gap-2">
                        <span className={cn('min-w-0 flex-1 truncate text-body', c.unread ? 'font-semibold text-fg' : 'font-medium text-fg')}>{title(c, chat.me)}</span>
                        <span className="shrink-0 text-caption text-fg-4">{clock(c.at)}</span>
                      </span>
                      <span className="flex items-center gap-2">
                        <span className={cn('min-w-0 flex-1 truncate text-secondary', c.unread ? 'text-fg-2' : 'text-fg-3')}>{preview}</span>
                        {c.unread > 0 && (
                          <span className="tabular-nums grid h-[18px] min-w-[18px] shrink-0 place-items-center rounded-full bg-accent px-1.5 text-[11px] font-semibold text-white">
                            {c.unread > 99 ? '99+' : c.unread}
                          </span>
                        )}
                      </span>
                    </span>
                  </Link>
                </li>
              );
            })}
          </ul>
        )}
      </div>
      <NewDirect open={making === 'direct'} onClose={() => setMaking(null)} />
      <NewGroup open={making === 'group'} onClose={() => setMaking(null)} />
    </>
  );
}

function useView(id: string) {
  return useQuery({
    queryKey: keys.conversation(id),
    queryFn: ({ signal }) => api.get<ConversationView>(`/chat/conversations/${id}`, signal),
    retry: (n, e) => !(e instanceof ApiError && e.status === 404) && n < 2,
  });
}

function Thread({ id }: { id: string }) {
  const chat = useChat();
  const view = useView(id);
  const queryClient = useQueryClient();
  const [messages, setMessages] = useState<ChatMessage[] | null>(null);
  const [more, setMore] = useState(false);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const [settings, setSettings] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  const keepFrom = useRef<number | null>(null);
  const conversation = chat.conversations.find((c) => c.id === id);

  // The people in it, as the portal knows them: their names and pictures win over Stream's.
  const people = useMemo(() => {
    const map = new Map<string, Person>();
    for (const p of view.data?.members ?? []) map.set(p.id, p);
    return map;
  }, [view.data]);
  const nameOf = (u: ChatUser) => people.get(u.id)?.nickname ?? u.name;
  const pictureOf = (u: ChatUser) => (people.has(u.id) ? people.get(u.id)!.avatar_url : u.image);

  useEffect(() => {
    chat.setOpen(id);
    chat.markRead(id);
    return () => chat.setOpen(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

  useEffect(() => {
    if (!chat.client) return;
    let cancelled = false;
    const channel = chat.client.channel(chat.channelType, id);
    channel
      .query({ messages: { limit: PAGE }, state: true, watch: true })
      .then((res) => {
        if (cancelled) return;
        // eslint-disable-next-line @typescript-eslint/no-explicit-any
        const list = ((res as any).messages ?? []).filter((m: any) => m.type !== 'system' && !m.deleted_at).map(chatMessage);
        setMessages(list);
        setMore(((res as { messages?: unknown[] }).messages?.length ?? 0) >= PAGE);
      })
      .catch(() => !cancelled && setMessages([]));
    const off = chat.subscribe((event) => {
      if (event.type !== 'message.new' || String(event.channel_id ?? '') !== id || !event.message || event.message.type === 'system') return;
      const m = chatMessage(event.message);
      setMessages((list) => (list && !list.some((x) => x.id === m.id) ? [...list, m] : list));
      if (document.visibilityState === 'visible') chat.markRead(id);
    });
    const offChange = chat.subscribe((event) => {
      if (['member.added', 'member.removed', 'channel.updated'].includes(event.type) && String(event.channel_id ?? '') === id) {
        void queryClient.invalidateQueries({ queryKey: keys.conversation(id) });
      }
    });
    return () => {
      cancelled = true;
      off();
      offChange();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [chat.client, chat.channelType, id]);

  const older = async () => {
    if (!chat.client || !messages?.length) return;
    setLoadingOlder(true);
    try {
      const res = await chat.client.channel(chat.channelType, id).query({ messages: { limit: PAGE, id_lt: messages[0]!.id } });
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const list = ((res as any).messages ?? []).filter((m: any) => m.type !== 'system' && !m.deleted_at).map(chatMessage);
      keepFrom.current = scroller.current ? scroller.current.scrollHeight - scroller.current.scrollTop : null;
      setMessages((cur) => [...list.filter((m: ChatMessage) => !cur?.some((x) => x.id === m.id)), ...(cur ?? [])]);
      setMore(list.length >= PAGE);
    } finally {
      setLoadingOlder(false);
    }
  };

  // Stay at the bottom as messages come in, unless reading further up; keep the place when older ones load.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    if (keepFrom.current !== null) {
      el.scrollTop = el.scrollHeight - keepFrom.current;
      keepFrom.current = null;
    } else if (pinned.current) {
      el.scrollTop = el.scrollHeight;
    }
  }, [messages]);

  const send = useMutation({
    mutationFn: (text: string) => api.post<{ id: string }>(`/chat/conversations/${id}/messages`, { text }),
    onSuccess: (r, text) => {
      if (!chat.me) return;
      pinned.current = true;
      const mine = people.get(chat.me);
      setMessages((list) =>
        list && !list.some((x) => x.id === r.id)
          ? [...list, { id: r.id, text: text.trim(), user: { id: chat.me!, name: mine?.nickname ?? 'You', image: mine?.avatar_url ?? null }, created_at: new Date().toISOString(), type: 'regular' }]
          : list,
      );
    },
    onError: (e) => {
      failed(e);
      void view.refetch();
    },
  });

  if (view.isError) {
    return (
      <div className="grid flex-1 place-items-center p-8">
        <Empty icon={MessageSquare} title="Not found">
          This conversation does not exist, or you are no longer in it.
        </Empty>
      </div>
    );
  }

  const v = view.data;
  const heading = v ? (v.kind === 'group' ? v.name ?? 'Group' : v.members.find((m) => m.id !== chat.me)?.nickname ?? 'Conversation') : conversation ? title(conversation, chat.me) : '';
  const other = v?.kind === 'direct' ? v.members.find((m) => m.id !== chat.me) : undefined;

  return (
    <>
      <header className="flex h-[60px] shrink-0 items-center gap-3 border-b border-line px-4">
        <Link to="/messages" className="pressable -ml-1 grid size-8 place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg lg:hidden" aria-label="Back to conversations">
          <ArrowLeft className="size-4" />
        </Link>
        {other ? (
          <Avatar name={other.nickname} url={other.avatar_url} className="size-9 rounded-lg" />
        ) : (
          <span className="grid size-9 shrink-0 place-items-center rounded-lg bg-accent-soft text-accent-fg">
            <Users className="size-4" />
          </span>
        )}
        <div className="min-w-0 flex-1">
          <div className="truncate text-body font-semibold text-fg">{other ? <UserName user={other.id}>{other.nickname}</UserName> : heading}</div>
          <div className="truncate text-caption text-fg-3">{other ? `@${other.username}` : v ? `${v.members.length} ${v.members.length === 1 ? 'person' : 'people'}` : ''}</div>
        </div>
        {v?.kind === 'group' && (
          <Button size="icon-sm" variant="ghost" aria-label="Group settings" onClick={() => setSettings(true)}>
            <Settings2 />
          </Button>
        )}
      </header>

      <div
        ref={scroller}
        onScroll={(e) => {
          const el = e.currentTarget;
          pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
        }}
        className="min-h-0 flex-1 overflow-y-auto px-4 py-4"
        aria-live="polite"
      >
        {messages === null ? (
          <div className="grid h-full place-items-center text-accent">
            <Spinner className="size-4" />
          </div>
        ) : (
          <>
            {more && (
              <div className="flex justify-center pb-4">
                <Button size="sm" variant="ghost" loading={loadingOlder} onClick={() => void older()}>
                  Load earlier messages
                </Button>
              </div>
            )}
            {messages.length === 0 && <p className="pt-10 text-center text-secondary text-fg-3">No messages yet. Say hello.</p>}
            {messages.map((m, i) => {
              const prev = messages[i - 1];
              const newDay = !prev || new Date(prev.created_at).toDateString() !== new Date(m.created_at).toDateString();
              const joined = !newDay && prev && prev.user.id === m.user.id && new Date(m.created_at).getTime() - new Date(prev.created_at).getTime() < 5 * 60_000;
              return (
                <Fragment key={m.id}>
                  {newDay && (
                    <div className="flex items-center gap-3 py-3 text-caption text-fg-4">
                      <span className="h-px flex-1 bg-line" />
                      {dayLabel(m.created_at)}
                      <span className="h-px flex-1 bg-line" />
                    </div>
                  )}
                  <div className={cn('group flex gap-3 rounded-md px-2 hover:bg-fill-1', joined ? 'py-0.5' : 'mt-2 pt-1.5 pb-0.5')}>
                    {joined ? (
                      <span className="w-9 shrink-0 pt-0.5 text-right text-[10px] leading-5 text-fg-4 opacity-0 group-hover:opacity-100">
                        {new Date(m.created_at).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' })}
                      </span>
                    ) : (
                      <Avatar name={nameOf(m.user)} url={pictureOf(m.user)} className="size-9 rounded-lg" />
                    )}
                    <div className="min-w-0 flex-1">
                      {!joined && (
                        <div className="flex items-baseline gap-2">
                          <UserName user={m.user.id} className="text-body font-semibold text-fg">
                            {nameOf(m.user)}
                          </UserName>
                          <span className="text-caption text-fg-4">{clock(m.created_at)}</span>
                        </div>
                      )}
                      <p className="text-body whitespace-pre-wrap break-words text-fg-2">{m.text}</p>
                    </div>
                  </div>
                </Fragment>
              );
            })}
          </>
        )}
      </div>

      {v && !v.can_send ? (
        <p className="shrink-0 border-t border-line px-5 py-4 text-secondary text-fg-3">
          {v.reason === 'not_friends' ? `You and ${heading} are not friends any more, so you can't write here. What was said stays.` : `You can't message ${heading}.`}
        </p>
      ) : (
        <Composer disabled={!v} sending={send.isPending} onSend={(text) => send.mutateAsync(text).then(() => true, () => false)} placeholder={`Message ${heading}`} />
      )}

      {v?.kind === 'group' && <GroupSettings view={v} open={settings} onClose={() => setSettings(false)} />}
    </>
  );
}

function Composer({ onSend, sending, disabled, placeholder }: { onSend: (text: string) => Promise<boolean>; sending: boolean; disabled: boolean; placeholder: string }) {
  const [text, setText] = useState('');
  const box = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = `${Math.min(el.scrollHeight, 180)}px`;
  }, [text]);
  const submit = async () => {
    const t = text.trim();
    if (!t || sending || t.length > MAX_MESSAGE) return;
    if (await onSend(t)) setText('');
    box.current?.focus();
  };
  return (
    <form
      className="shrink-0 border-t border-line p-3"
      onSubmit={(e) => {
        e.preventDefault();
        void submit();
      }}
    >
      <div className="flex items-end gap-2 rounded-lg border border-line bg-fill-1 py-1.5 pr-1.5 pl-3 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
        <textarea
          ref={box}
          rows={1}
          value={text}
          disabled={disabled}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              void submit();
            }
          }}
          placeholder={placeholder}
          aria-label={placeholder}
          maxLength={MAX_MESSAGE}
          className="max-h-[180px] min-h-8 flex-1 resize-none bg-transparent py-1.5 text-body text-fg placeholder:text-fg-4 focus:outline-none"
        />
        <Button type="submit" size="icon-sm" variant="primary" aria-label="Send" loading={sending} disabled={!text.trim() || disabled}>
          <SendHorizontal />
        </Button>
      </div>
      {text.length > MAX_MESSAGE - 200 && <p className="pt-1 pl-1 text-caption text-fg-4">{MAX_MESSAGE - text.length} characters left</p>}
    </form>
  );
}

/** Friends to pick from, searchable. */
function FriendPicker({ picked, onToggle, exclude = [], single }: { picked: string[]; onToggle: (p: Person) => void; exclude?: string[]; single?: boolean }) {
  const friends = useFriends();
  const [q, setQ] = useState('');
  const list = (friends.data?.friends ?? []).filter((f) => !exclude.includes(f.id) && (!q || f.nickname.toLowerCase().includes(q.toLowerCase()) || f.username.includes(q.toLowerCase().replace(/^@/, ''))));
  return (
    <div className="flex flex-col gap-2">
      <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search friends" aria-label="Search friends" />
      <ul className="-mx-2 max-h-72 overflow-y-auto">
        {friends.isPending && (
          <li className="grid h-16 place-items-center text-accent">
            <Spinner className="size-4" />
          </li>
        )}
        {!friends.isPending && list.length === 0 && <li className="px-2 py-3 text-secondary text-fg-3">{q ? 'No friend matches.' : 'No friends to add.'}</li>}
        {list.map((f) => (
          <li key={f.id}>
            <button type="button" className="flex w-full cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-left hover:bg-fill-2" onClick={() => onToggle(f)}>
              <Avatar name={f.nickname} url={f.avatar_url} />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-body font-medium text-fg">{f.nickname}</span>
                <span className="block truncate text-caption text-fg-3">@{f.username}</span>
              </span>
              {!single && <Checkbox checked={picked.includes(f.id)} onCheckedChange={() => onToggle(f)} label={`Add ${f.nickname}`} />}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

function NewDirect({ open, onClose }: { open: boolean; onClose: () => void }) {
  const navigate = useNavigate();
  const start = useMutation({
    mutationFn: (user: string) => api.post<{ id: string }>('/chat/direct', { user }),
    onSuccess: (r) => {
      onClose();
      navigate(`/messages/${r.id}`);
    },
    onError: failed,
  });
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()} title="Message a friend" description="Only friends who take messages can be written to.">
      <FriendPicker single picked={[]} onToggle={(p) => !start.isPending && start.mutate(p.id)} />
    </Dialog>
  );
}

function NewGroup({ open, onClose }: { open: boolean; onClose: () => void }) {
  const navigate = useNavigate();
  const [name, setName] = useState('');
  const [picked, setPicked] = useState<string[]>([]);
  useEffect(() => {
    if (open) {
      setName('');
      setPicked([]);
    }
  }, [open]);
  const create = useMutation({
    mutationFn: () => api.post<{ id: string }>('/chat/groups', { name: name.trim(), members: picked }),
    onSuccess: (r) => {
      onClose();
      navigate(`/messages/${r.id}`);
    },
    onError: failed,
  });
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title="New group"
      description="Up to 25 people. You can add more friends later."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" loading={create.isPending} disabled={!name.trim() || picked.length === 0} onClick={() => create.mutate()}>
            Create group{picked.length ? ` (${picked.length + 1})` : ''}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <Field label="Name">{(p) => <Input {...p} value={name} onChange={(e) => setName(e.target.value)} maxLength={48} placeholder="Weekend crew" autoFocus />}</Field>
        <FriendPicker picked={picked} onToggle={(p) => setPicked((l) => (l.includes(p.id) ? l.filter((x) => x !== p.id) : l.length < 24 ? [...l, p.id] : l))} />
      </div>
    </Dialog>
  );
}

function GroupSettings({ view, open, onClose }: { view: ConversationView; open: boolean; onClose: () => void }) {
  const chat = useChat();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const owner = view.owner_id === chat.me;
  const [name, setName] = useState(view.name ?? '');
  const [adding, setAdding] = useState<string[] | null>(null);
  const [confirm, setConfirm] = useState<'leave' | 'delete' | null>(null);
  useEffect(() => setName(view.name ?? ''), [view.name]);
  const fresh = (v?: ConversationView) => {
    if (v) queryClient.setQueryData(keys.conversation(view.id), v);
    else void queryClient.invalidateQueries({ queryKey: keys.conversation(view.id) });
    chat.reload();
  };
  const rename = useMutation({
    mutationFn: () => api.patch<ConversationView>(`/chat/groups/${view.id}`, { name: name.trim() }),
    onSuccess: (v) => {
      fresh(v);
      toast.success('Renamed.');
    },
    onError: failed,
  });
  const add = useMutation({
    mutationFn: (members: string[]) => api.post<ConversationView>(`/chat/groups/${view.id}/members`, { members }),
    onSuccess: (v) => {
      fresh(v);
      setAdding(null);
    },
    onError: failed,
  });
  const remove = useMutation({
    mutationFn: (user: string) => api.delete(`/chat/groups/${view.id}/members/${user}`),
    onSuccess: (_, user) => {
      if (user === chat.me) {
        onClose();
        chat.reload();
        navigate('/messages');
      } else fresh();
    },
    onError: failed,
  });
  const destroy = useMutation({
    mutationFn: () => api.delete(`/chat/groups/${view.id}`),
    onSuccess: () => {
      onClose();
      chat.reload();
      navigate('/messages');
    },
    onError: failed,
  });

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()} title={view.name ?? 'Group'} description={owner ? 'You own this group.' : 'Only the owner can rename it or change who is in it.'}>
      <div className="flex flex-col gap-5 pb-4">
        {owner && (
          <form
            className="flex items-end gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              if (name.trim() && name.trim() !== view.name) rename.mutate();
            }}
          >
            <div className="min-w-0 flex-1">
              <Field label="Name">{(p) => <Input {...p} value={name} onChange={(e) => setName(e.target.value)} maxLength={48} />}</Field>
            </div>
            <Button type="submit" loading={rename.isPending} disabled={!name.trim() || name.trim() === view.name}>
              <Pencil /> Rename
            </Button>
          </form>
        )}

        <div>
          <div className="flex items-center justify-between pb-1.5">
            <h3 className="text-secondary font-semibold text-fg-2">
              {view.members.length} {view.members.length === 1 ? 'person' : 'people'}
            </h3>
            {owner && adding === null && (
              <Button size="sm" variant="ghost" onClick={() => setAdding([])}>
                <UserPlus /> Add friends
              </Button>
            )}
          </div>
          {adding !== null ? (
            <div className="flex flex-col gap-3">
              <FriendPicker picked={adding} exclude={view.members.map((m) => m.id)} onToggle={(p) => setAdding((l) => (l!.includes(p.id) ? l!.filter((x) => x !== p.id) : [...l!, p.id]))} />
              <div className="flex justify-end gap-2">
                <Button variant="ghost" onClick={() => setAdding(null)}>
                  Cancel
                </Button>
                <Button variant="primary" disabled={!adding.length} loading={add.isPending} onClick={() => add.mutate(adding)}>
                  Add {adding.length || ''}
                </Button>
              </div>
            </div>
          ) : (
            <ul className="-mx-2">
              {view.members.map((m) => (
                <li key={m.id} className="flex items-center gap-3 rounded-md px-2 py-1.5 hover:bg-fill-1">
                  <Avatar name={m.nickname} url={m.avatar_url} />
                  <span className="min-w-0 flex-1">
                    <UserName user={m.id} className="block truncate text-body font-medium text-fg">
                      {m.nickname}
                    </UserName>
                    <span className="block truncate text-caption text-fg-3">{m.id === view.owner_id ? 'Owner' : `@${m.username}`}</span>
                  </span>
                  {owner && m.id !== chat.me && (
                    <Button size="icon-sm" variant="ghost" aria-label={`Remove ${m.nickname}`} loading={remove.isPending && remove.variables === m.id} onClick={() => remove.mutate(m.id)}>
                      <UserMinus />
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="flex flex-wrap justify-end gap-2 border-t border-line pt-4">
          <Button variant="ghost" onClick={() => setConfirm('leave')}>
            <LogOut /> Leave group
          </Button>
          {owner && (
            <Button variant="danger" onClick={() => setConfirm('delete')}>
              <Trash2 /> Delete group
            </Button>
          )}
        </div>
      </div>
      <Confirm
        open={confirm === 'leave'}
        onOpenChange={(o) => !o && setConfirm(null)}
        title="Leave this group?"
        description={owner ? 'Whoever joined first after you becomes its owner. If you are the last one, the group is deleted.' : 'You stop seeing its messages. Its owner can add you back.'}
        confirmLabel="Leave group"
        loading={remove.isPending}
        onConfirm={() => chat.me && remove.mutate(chat.me)}
      />
      <Confirm
        open={confirm === 'delete'}
        onOpenChange={(o) => !o && setConfirm(null)}
        title="Delete this group?"
        description="Its messages are deleted for everyone. This cannot be undone."
        confirmLabel="Delete group"
        loading={destroy.isPending}
        onConfirm={() => destroy.mutate()}
      />
    </Dialog>
  );
}
