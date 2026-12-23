// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// What the package asks for, and what it gets: the portal's own answers, field by field
// (docs/api.md). The host brings the calls (`SocialApi`): the portal with its session, the
// launcher and the in-game overlay with the launcher's token.

export interface Person {
  id: string;
  username: string;
  nickname: string;
  /** An address the host's page can load as it is. */
  avatar_url: string | null;
}

export interface Friend extends Person {
  /** Has the portal or the launcher open, or plays. */
  online: boolean;
  /** On a server now. */
  playing: boolean;
  /** Which one, when it is listed; an unlisted server stays private. */
  server: { id: string; name: string; icon_url: string | null } | null;
}

export interface Friends {
  friends: Friend[];
  incoming: Person[];
  outgoing: Person[];
  blocked: Person[];
}

/** A conversation as the portal keeps it: who is in it, and whether you can write. */
export interface ConversationView {
  id: string;
  kind: 'direct' | 'group';
  name: string | null;
  owner_id: string | null;
  members: Person[];
  can_send: boolean;
  reason: 'not_friends' | 'cannot_message' | null;
}

/** What the page needs to connect to Stream as you. */
export interface ChatToken {
  api_key: string;
  user_id: string;
  token: string;
  expires: number;
  channel_type: string;
}

export interface Ticket {
  id: string;
  number: number;
  subject: string;
  category: string;
  status: 'open' | 'answered' | 'closed';
  username: string;
  created_at: string;
  updated_at: string;
}

export interface TicketMessage {
  id: string;
  staff: boolean;
  author: string | null;
  body: string;
  created_at: string;
}

export interface TicketDetail extends Ticket {
  messages: TicketMessage[];
}

export interface ProfileServer {
  id: string;
  name: string;
  description: string;
  region: string;
  online: boolean;
  players: number | null;
  max_players: number | null;
  icon_url: string | null;
}

export interface ProfileAsset {
  id: string;
  name: string;
  description: string;
  updated_at: string;
}

export interface Relation {
  me: boolean;
  friend: 'none' | 'friends' | 'outgoing' | 'incoming';
  /** You blocked them. */
  blocked: boolean;
  can_request: boolean;
  can_message: boolean;
}

/** Someone's profile as you may see it: a null part is hidden from you. */
export interface Profile {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
  joined: string;
  staff: boolean;
  about: string | null;
  servers: ProfileServer[] | null;
  assets: ProfileAsset[] | null;
  /** Null when signed out. */
  relation: Relation | null;
}

export type ReportKind = 'player' | 'server';

/**
 * The calls the package makes. Each answers what the portal's API does, or fails with an error
 * that carries the API's `status` and `code` and its message (`RequestFailure`, errors.ts).
 */
export interface SocialApi {
  friends(signal?: AbortSignal): Promise<Friends>;
  /** Asks to be friends; `friends` when they had asked you already. */
  requestFriend(username: string): Promise<{ status: 'requested' | 'friends' }>;
  acceptFriend(user: string): Promise<unknown>;
  /** Ends a friendship, declines their request or takes yours back. */
  removeFriend(user: string): Promise<unknown>;
  blockPerson(user: string): Promise<unknown>;
  unblockPerson(user: string): Promise<unknown>;
  /** Someone's profile, by id or username. */
  profile(user: string, signal?: AbortSignal): Promise<Profile>;
  report(kind: ReportKind, target: string, reason: string, details: string): Promise<unknown>;

  /** Status 503 when the portal has messages turned off. */
  chatToken(): Promise<ChatToken>;
  conversation(id: string, signal?: AbortSignal): Promise<ConversationView>;
  sendMessage(conversation: string, text: string): Promise<{ id: string }>;
  markRead(conversation: string): Promise<unknown>;
  /** The conversation with one person, made the first time. */
  startDirect(user: string): Promise<{ id: string }>;
  createGroup(name: string, members: string[]): Promise<{ id: string }>;
  renameGroup(group: string, name: string): Promise<ConversationView>;
  addMembers(group: string, members: string[]): Promise<ConversationView>;
  /** Removes someone from a group; removing yourself leaves it. */
  removeMember(group: string, user: string): Promise<unknown>;
  deleteGroup(group: string): Promise<unknown>;

  tickets(signal?: AbortSignal): Promise<Ticket[]>;
  ticket(id: string, signal?: AbortSignal): Promise<TicketDetail>;
  openTicket(subject: string, category: string, body: string): Promise<TicketDetail>;
  replyToTicket(id: string, body: string): Promise<TicketDetail>;
  closeTicket(id: string): Promise<TicketDetail>;
}
