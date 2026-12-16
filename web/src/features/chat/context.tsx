// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQueryClient } from '@tanstack/react-query';
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { StreamChat } from 'stream-chat';
import { ApiError } from '@/lib/api';
import { ticketsChanged } from '@/features/support';
import { chatToken, markRead as markReadOnServer, type ChatToken } from './api';
import { byRecent, chatMessage, conversation, withMessage, type Conversation, type Raw } from './stream';

/*
 * Messages and live updates. The portal's API decides who talks to whom and sends every message;
 * Stream Chat holds the open connection the portal's hosting cannot (see the API's chat.rs). This
 * page only reads through Stream: the conversations it is in, and events as they happen. The
 * client is loaded on first use, so pages that never touch messages do not carry it. The
 * shapes it reads are in stream.ts.
 *
 * Events in: `message.new` (a conversation open here), `notification.message_new` (one that is
 * not), membership and channel changes (reload the list), and `ticket_updated` (a support ticket
 * changed: its pages fetch it again).
 */

type Status = 'off' | 'connecting' | 'ready' | 'error';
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

/**
 * Signs in to Stream with a token from the portal, and asks the portal for a new one whenever
 * Stream wants it. 'off' when the portal has no Stream keys; null when the page went away first.
 */
async function connect(cancelled: () => boolean, made: (c: StreamChat) => void): Promise<{ client: StreamChat; first: ChatToken } | 'off' | 'error' | null> {
  let first: ChatToken;
  try {
    first = await chatToken();
  } catch (e) {
    return e instanceof ApiError && e.status === 503 ? 'off' : 'error';
  }
  const { StreamChat } = await import('stream-chat');
  if (cancelled()) return null;
  const c = new StreamChat(first.api_key);
  made(c);
  let initial: string | null = first.token;
  try {
    await c.connectUser({ id: first.user_id }, async () => {
      if (initial) {
        const t = initial;
        initial = null;
        return t;
      }
      return (await chatToken()).token;
    });
  } catch {
    return 'error';
  }
  return { client: c, first };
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
      const done = await connect(() => cancelled, (c) => (made = c));
      if (done === null) return;
      if (typeof done === 'string') {
        if (!cancelled) setStatus(done);
        return;
      }
      if (cancelled) {
        void done.client.disconnectUser();
        return;
      }
      const { client: c, first } = done;
      unsubscribe = c.on((event: Raw) => {
        for (const l of listeners.current) l(event);
        switch (event.type) {
          case 'ticket_updated':
            ticketsChanged(queryClient);
            break;
          case 'message.new': {
            const id = String(event.channel_id ?? event.cid?.split(':')[1] ?? '');
            if (!event.message || event.message.type === 'system') break;
            const m = chatMessage(event.message);
            let known = false;
            setConversations((list) => {
              known = list.some((x) => x.id === id);
              return withMessage(list, id, m, userId, open.current);
            });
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
    void markReadOnServer(id).catch(() => undefined);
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
