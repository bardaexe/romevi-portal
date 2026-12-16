// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { chatKeys } from '../api';
import { useChat } from '../context';
import { chatMessage, type ChatMessage, type Raw } from '../stream';

const PAGE = 50;

/** Stream's messages as the thread shows them: no system notes, nothing deleted. */
function shown(res: Raw): ChatMessage[] {
  return (res.messages ?? []).filter((m: Raw) => m.type !== 'system' && !m.deleted_at).map(chatMessage);
}

/**
 * A conversation's messages from Stream: the latest page, new ones as they come, and earlier
 * pages on request. The scroller stays at the bottom unless you read further up, and keeps its
 * place when earlier messages load.
 */
export function useMessages(id: string) {
  const chat = useChat();
  const queryClient = useQueryClient();
  const [messages, setMessages] = useState<ChatMessage[] | null>(null);
  const [more, setMore] = useState(false);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  const keepFrom = useRef<number | null>(null);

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
        setMessages(shown(res));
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
        void queryClient.invalidateQueries({ queryKey: chatKeys.conversation(id) });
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
      const list = shown(res);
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

  /** A message you sent, shown at once (Stream's own copy is then skipped). */
  const add = (m: ChatMessage) => {
    pinned.current = true;
    setMessages((list) => (list && !list.some((x) => x.id === m.id) ? [...list, m] : list));
  };

  return { messages, more, loadingOlder, older, add, scroller, pinned };
}
