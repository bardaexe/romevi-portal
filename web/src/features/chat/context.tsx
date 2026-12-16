// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQueryClient } from '@tanstack/react-query';
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import type { StreamChat } from 'stream-chat';
import { ApiError } from '@/lib/api';
import { ticketsChanged } from '@/features/support';
import { chatToken, markRead as markReadOnServer, type ChatToken } from './api';
import { byRecent, chatMessage, conversation, withMessage, type Conversation, type Raw } from './stream';

/** Conversations the list loads: the most recent ones. */
const CONVERSATIONS_LOADED = 30;
/** How long the list waits for more changes before it loads again. */
const RELOAD_DELAY_MS = 250;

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
async function connect(cancelled: () => boolean, made: (client: StreamChat) => void): Promise<{ client: StreamChat; first: ChatToken } | 'off' | 'error' | null> {
  let first: ChatToken;
  try {
    first = await chatToken();
  } catch (error) {
    return error instanceof ApiError && error.status === 503 ? 'off' : 'error';
  }
  const { StreamChat } = await import('stream-chat');
  if (cancelled()) return null;
  const client = new StreamChat(first.api_key);
  made(client);
  let initial: string | null = first.token;
  try {
    await client.connectUser({ id: first.user_id }, async () => {
      if (initial) {
        const token = initial;
        initial = null;
        return token;
      }
      return (await chatToken()).token;
    });
  } catch {
    return 'error';
  }
  return { client, first };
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
    async (chatClient: StreamChat, type: string) => {
      try {
        const response: Raw = await chatClient.queryChannels({
          filter_conditions: { type, members: { $in: [userId] } },
          sort: [{ field: 'last_message_at', direction: -1 }],
          limit: CONVERSATIONS_LOADED,
          message_limit: 1,
          state: true,
          watch: true,
          presence: false,
        } as Raw);
        const list: Conversation[] = (response?.channels ?? []).map((entry: Raw) => conversation(entry, userId));
        setConversations(
          list
            .map((entry) => (entry.id === open.current ? { ...entry, unread: 0 } : entry))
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
      const done = await connect(() => cancelled, (chatClient) => (made = chatClient));
      if (done === null) return;
      if (typeof done === 'string') {
        if (!cancelled) setStatus(done);
        return;
      }
      if (cancelled) {
        void done.client.disconnectUser();
        return;
      }
      const { client: chatClient, first } = done;
      unsubscribe = chatClient.on((event: Raw) => {
        for (const listener of listeners.current) listener(event);
        switch (event.type) {
          case 'ticket_updated':
            ticketsChanged(queryClient);
            break;
          case 'message.new': {
            const id = String(event.channel_id ?? event.cid?.split(':')[1] ?? '');
            if (!event.message || event.message.type === 'system') break;
            const message = chatMessage(event.message);
            let known = false;
            setConversations((list) => {
              known = list.some((entry) => entry.id === id);
              return withMessage(list, id, message, userId, open.current);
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
        reloadTimer.current = window.setTimeout(() => void load(chatClient, first.channel_type), RELOAD_DELAY_MS);
      }
      setChannelType(first.channel_type);
      setClient(chatClient);
      setStatus('ready');
      await load(chatClient, first.channel_type);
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
    setConversations((list) => list.map((entry) => (entry.id === id && entry.unread ? { ...entry, unread: 0 } : entry)));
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
      unread: conversations.reduce((total, chatConversation) => total + chatConversation.unread, 0),
      setOpen: (id) => {
        open.current = id;
      },
      markRead,
      reload: () => {
        if (client) void load(client, channelType);
      },
      subscribe: (listener) => {
        listeners.current.add(listener);
        return () => listeners.current.delete(listener);
      },
      shown,
      show: setShown,
    }),
    [status, client, userId, channelType, conversations, loaded, markRead, load, shown],
  );

  return <ChatContext.Provider value={value}>{children}</ChatContext.Provider>;
}

export function useChat(): ChatContextValue {
  const chat = useContext(ChatContext);
  if (!chat) throw new Error('useChat outside ChatProvider');
  return chat;
}

/** How many messages wait unread, across conversations: for the friends button's dot. */
export function useUnreadMessages() {
  return useContext(ChatContext)?.unread ?? 0;
}
