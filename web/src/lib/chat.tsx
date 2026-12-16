// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQueryClient } from '@tanstack/react-query';
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { StreamChat } from 'stream-chat';
import { api, ApiError } from './api';
import { keys } from './queries';
import type { ChatToken } from './types';

/*
 * Messages and live updates. The portal's API decides who talks to whom and sends every message;
 * Stream Chat holds the open connection the portal's hosting cannot (see the API's chat.rs). This
 * page only reads through Stream: the conversations it is in, and events as they happen. The
 * client is loaded on first use, so pages that never touch messages do not carry it.
 *
 * Events in: `message.new` (a conversation open here), `notification.message_new` (one that is
 * not), membership and channel changes (reload the list), and `ticket_updated` (a support ticket
 * changed: its pages fetch it again).
 */

export interface ChatUser {
  id: string;
  name: string;
  image: string | null;
}

export interface ChatMessage {
  id: string;
  text: string;
  user: ChatUser;
  created_at: string;
  /** `regular`, or `system` for Stream's notes ("X joined"). */
  type: string;
}

export interface Conversation {
  id: string;
  kind: 'direct' | 'group';
  name: string | null;
  owner: string | null;
  members: ChatUser[];
  last: ChatMessage | null;
  /** When it last moved: its last message, or when it began. */
  at: string;
  unread: number;
}

type Status = 'off' | 'connecting' | 'ready' | 'error';
// Stream's events and responses, read field by field.
type Raw = any;
type Listener = (event: Raw) => void;

interface ChatContextValue {
  status: Status;
  me: string | null;
  client: StreamChat | null;
  channelType: string;
  conversations: Conversation[];
  loaded: boolean;
  unread: number;
  /** The conversation open on screen: its new messages do not count as unread. */
  setOpen: (id: string | null) => void;
  markRead: (id: string) => void;
  reload: () => void;
  subscribe: (listener: Listener) => () => void;
  /** The conversation shown in the friends list, if one is. */
  shown: string | null;
  show: (id: string | null) => void;
}

const ChatContext = createContext<ChatContextValue | null>(null);

function iso(v: unknown): string {
  if (v instanceof Date) return v.toISOString();
  return typeof v === 'string' ? v : new Date().toISOString();
}

export function chatUser(u: Raw): ChatUser {
  return { id: String(u?.id ?? ''), name: String(u?.name || u?.id || 'Someone'), image: u?.image || null };
}

export function chatMessage(m: Raw): ChatMessage {
  return { id: String(m.id), text: String(m.text ?? ''), user: chatUser(m.user), created_at: iso(m.created_at), type: String(m.type ?? 'regular') };
}

/** A channel's own field, whether Stream sends custom fields flat or under `custom`. */
function field(c: Raw, name: string): string | null {
  const v = c?.[name] ?? c?.custom?.[name];
  return v == null ? null : String(v);
}

function conversation(entry: Raw, me: string): Conversation {
  const c = entry.channel ?? {};
  const messages: Raw[] = (entry.messages ?? []).filter((m: Raw) => m.type !== 'system' && !m.deleted_at);
  const last = messages.at(-1);
  const read = (entry.read ?? []).find((r: Raw) => r.user?.id === me);
  return {
    id: String(c.id),
    kind: field(c, 'kind') === 'group' ? 'group' : 'direct',
    name: field(c, 'name'),
    owner: field(c, 'owner'),
    members: (entry.members ?? []).map((m: Raw) => chatUser(m.user ?? { id: m.user_id })),
    last: last ? chatMessage(last) : null,
    at: iso(c.last_message_at ?? c.created_at),
    unread: Number(read?.unread_messages ?? 0),
  };
}

const byRecent = (a: Conversation, b: Conversation) => b.at.localeCompare(a.at);

/** A conversation's title as you see it: the group's name, or the other person. */
export function title(c: Conversation, me: string | null): string {
  if (c.kind === 'group') return c.name || 'Group';
  return c.members.find((m) => m.id !== me)?.name ?? 'Conversation';
}

export function ChatProvider({ userId, children }: { userId: string; children: ReactNode }) {
  const queryClient = useQueryClient();
  const [status, setStatus] = useState<Status>('connecting');
  const [client, setClient] = useState<StreamChat | null>(null);
  const [channelType, setChannelType] = useState('romevi');
  const [conversations, setConversations] = useState<Conversation[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [shown, setShown] = useState<string | null>(null);
  const listeners = useRef(new Set<Listener>());
  const open = useRef<string | null>(null);
  const reloadTimer = useRef<number | undefined>(undefined);

  const load = useCallback(
    async (c: StreamChat, type: string) => {
      try {
        const res: Raw = await c.queryChannels({
          filter_conditions: { type, members: { $in: [userId] } },
          sort: [{ field: 'last_message_at', direction: -1 }],
          limit: 30,
          message_limit: 1,
          state: true,
          watch: true,
          presence: false,
        } as Raw);
        const list: Conversation[] = (res?.channels ?? []).map((e: Raw) => conversation(e, userId));
        setConversations(
          list
            .map((x) => (x.id === open.current ? { ...x, unread: 0 } : x))
            .sort(byRecent),
        );
      } finally {
        setLoaded(true);
      }
    },
    [userId],
  );

  useEffect(() => {
    let cancelled = false;
    let made: StreamChat | null = null;
    let unsubscribe: (() => void) | undefined;
    setStatus('connecting');
    (async () => {
      let first: ChatToken;
      try {
        first = await api.get<ChatToken>('/chat/token');
      } catch (e) {
        if (!cancelled) setStatus(e instanceof ApiError && e.status === 503 ? 'off' : 'error');
        return;
      }
      const { StreamChat } = await import('stream-chat');
      if (cancelled) return;
      const c = new StreamChat(first.api_key);
      made = c;
      let initial: string | null = first.token;
      try {
        await c.connectUser({ id: first.user_id }, async () => {
          if (initial) {
            const t = initial;
            initial = null;
            return t;
          }
          return (await api.get<ChatToken>('/chat/token')).token;
        });
      } catch {
        if (!cancelled) setStatus('error');
        return;
      }
      if (cancelled) {
        void c.disconnectUser();
        return;
      }
      unsubscribe = c.on((event: Raw) => {
        for (const l of listeners.current) l(event);
        switch (event.type) {
          case 'ticket_updated':
            void queryClient.invalidateQueries({ queryKey: keys.tickets });
            void queryClient.invalidateQueries({ queryKey: ['staff-tickets'] });
            break;
          case 'message.new': {
            const id = String(event.channel_id ?? event.cid?.split(':')[1] ?? '');
            if (!event.message || event.message.type === 'system') break;
            const m = chatMessage(event.message);
            let known = false;
            setConversations((list) =>
              list
                .map((x) => {
                  if (x.id !== id) return x;
                  known = true;
                  const mine = m.user.id === userId;
                  return { ...x, last: m, at: m.created_at, unread: mine || open.current === id ? 0 : x.unread + 1 };
                })
                .sort(byRecent),
            );
            if (!known) scheduleReload();
            break;
          }
          case 'notification.message_new':
          case 'notification.added_to_channel':
          case 'notification.removed_from_channel':
          case 'channel.deleted':
          case 'channel.updated':
          case 'member.added':
          case 'member.removed':
          case 'user.updated':
            scheduleReload();
            break;
        }
      }).unsubscribe;
      function scheduleReload() {
        window.clearTimeout(reloadTimer.current);
        reloadTimer.current = window.setTimeout(() => void load(c, first.channel_type), 250);
      }
      setChannelType(first.channel_type);
      setClient(c);
      setStatus('ready');
      await load(c, first.channel_type);
    })();
    return () => {
      cancelled = true;
      unsubscribe?.();
      window.clearTimeout(reloadTimer.current);
      if (made) void made.disconnectUser();
      setClient(null);
      setConversations([]);
      setLoaded(false);
    };
  }, [userId, load, queryClient]);

  const markRead = useCallback((id: string) => {
    setConversations((list) => list.map((x) => (x.id === id && x.unread ? { ...x, unread: 0 } : x)));
    void api.post(`/chat/conversations/${id}/read`).catch(() => undefined);
  }, []);

  const value = useMemo<ChatContextValue>(
    () => ({
      status,
      me: client ? userId : null,
      client,
      channelType,
      conversations,
      loaded,
      unread: conversations.reduce((n, c) => n + c.unread, 0),
      setOpen: (id) => {
        open.current = id;
      },
      markRead,
      reload: () => {
        if (client) void load(client, channelType);
      },
      subscribe: (l) => {
        listeners.current.add(l);
        return () => listeners.current.delete(l);
      },
      shown,
      show: setShown,
    }),
    [status, client, userId, channelType, conversations, loaded, markRead, load, shown],
  );

  return <ChatContext.Provider value={value}>{children}</ChatContext.Provider>;
}

export function useChat(): ChatContextValue {
  const v = useContext(ChatContext);
  if (!v) throw new Error('useChat outside ChatProvider');
  return v;
}

/** How many messages wait unread, across conversations: for the friends button's dot. */
export function useUnreadMessages() {
  return useContext(ChatContext)?.unread ?? 0;
}
