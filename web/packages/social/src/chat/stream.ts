// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Text } from '../text';

// Stream's channels, messages and users, read field by field into the portal's own shapes.

// Stream's events and responses, read field by field.
export type Raw = any;

/** The part of Stream's client that messages use: the host brings it, or something that acts alike (`SocialHost.chatClient`). */
export interface ChatClient {
  connectUser(user: { id: string }, token: () => Promise<string>): Promise<unknown>;
  disconnectUser(): Promise<unknown>;
  queryChannels(query: Raw): Promise<Raw>;
  channel(type: string, id: string): { query(options: Raw): Promise<Raw> };
  on(listener: (event: Raw) => void): { unsubscribe: () => void };
}

export interface ChatUser {
  id: string;
  /** Their nickname, as Stream has it; empty when it does not know them. */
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

function iso(value: unknown): string {
  if (value instanceof Date) return value.toISOString();
  return typeof value === 'string' ? value : new Date().toISOString();
}

export function chatUser(user: Raw): ChatUser {
  return { id: String(user?.id ?? ''), name: String(user?.name || user?.id || ''), image: user?.image || null };
}

export function chatMessage(message: Raw): ChatMessage {
  return { id: String(message.id), text: String(message.text ?? ''), user: chatUser(message.user), created_at: iso(message.created_at), type: String(message.type ?? 'regular') };
}

/** A channel's own field, whether Stream sends custom fields flat or under `custom`. */
function field(channel: Raw, name: string): string | null {
  const value = channel?.[name] ?? channel?.custom?.[name];
  return value == null ? null : String(value);
}

export function conversation(entry: Raw, me: string): Conversation {
  const channel = entry.channel ?? {};
  const messages: Raw[] = (entry.messages ?? []).filter((message: Raw) => message.type !== 'system' && !message.deleted_at);
  const last = messages.at(-1);
  const read = (entry.read ?? []).find((receipt: Raw) => receipt.user?.id === me);
  return {
    id: String(channel.id),
    kind: field(channel, 'kind') === 'group' ? 'group' : 'direct',
    name: field(channel, 'name'),
    owner: field(channel, 'owner'),
    members: (entry.members ?? []).map((member: Raw) => chatUser(member.user ?? { id: member.user_id })),
    last: last ? chatMessage(last) : null,
    at: iso(channel.last_message_at ?? channel.created_at),
    unread: Number(read?.unread_messages ?? 0),
  };
}

/**
 * The list after a new message in conversation `id`: its last message and time change, and it
 * counts as unread unless it is yours or the conversation is open.
 */
export function withMessage(list: Conversation[], id: string, message: ChatMessage, me: string, open: string | null): Conversation[] {
  return list
    .map((entry) => {
      if (entry.id !== id) return entry;
      const mine = message.user.id === me;
      return { ...entry, last: message, at: message.created_at, unread: mine || open === id ? 0 : entry.unread + 1 };
    })
    .sort(byRecent);
}

export const byRecent = (a: Conversation, b: Conversation) => b.at.localeCompare(a.at);

/** A conversation's title as you see it: the group's name, or the other person. */
export function title(chatConversation: Conversation, me: string | null, text: Text): string {
  if (chatConversation.kind === 'group') return chatConversation.name || text('chat.group');
  return chatConversation.members.find((member) => member.id !== me)?.name || text('chat.conversation');
}
