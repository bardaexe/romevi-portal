// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Stream's channels, messages and users, read field by field into the portal's own shapes.

// Stream's events and responses, read field by field.
export type Raw = any;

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

export function conversation(entry: Raw, me: string): Conversation {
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

/**
 * The list after a new message in conversation `id`: its last message and time change, and it
 * counts as unread unless it is yours or the conversation is open.
 */
export function withMessage(list: Conversation[], id: string, m: ChatMessage, me: string, open: string | null): Conversation[] {
  return list
    .map((x) => {
      if (x.id !== id) return x;
      const mine = m.user.id === me;
      return { ...x, last: m, at: m.created_at, unread: mine || open === id ? 0 : x.unread + 1 };
    })
    .sort(byRecent);
}

export const byRecent = (a: Conversation, b: Conversation) => b.at.localeCompare(a.at);

/** A conversation's title as you see it: the group's name, or the other person. */
export function title(c: Conversation, me: string | null): string {
  if (c.kind === 'group') return c.name || 'Group';
  return c.members.find((m) => m.id !== me)?.name ?? 'Conversation';
}
