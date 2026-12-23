// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// A portal and a Stream that live in memory, with made-up people: for the example, and for the
// package's tests. A host's own browser mock can be built the same way.
import type { ChatClient, ConversationView, Friends, Person, Profile, SocialApi, TicketDetail } from '@romevi/social';

const MINUTE_MS = 60_000;
const MINUTES_PER_DAY = 1440;
const NOT_FOUND = 404;
const NOT_MADE_YET = 'gone';

const ago = (minutes: number) => new Date(Date.now() - minutes * MINUTE_MS).toISOString();
const person = (id: string, nickname: string): Person => ({ id, username: nickname.toLowerCase(), nickname, avatar_url: null });

export const you = person('you', 'Robin');
export const mara = person('mara', 'Mara');
const lena = person('lena', 'Lena');
const omar = person('omar', 'Omar');
const kai = person('kai', 'Kai');
const people = [you, mara, lena, omar, kai];

/** A refused request as a host throws it: the API's status, code and message. */
export class MemoryFailure extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

interface Said {
  id: string;
  text: string;
  from: Person;
  at: string;
}

const streamUser = (someone: Person) => ({ id: someone.id, name: someone.nickname });
const streamMessage = (said: Said) => ({ id: said.id, text: said.text, type: 'regular', user: streamUser(said.from), created_at: said.at });

/** What a host's core would be: the calls, the live connection, and a way to say something as someone else. */
export function memoryPortal() {
  const friends: Friends = {
    friends: [
      { ...mara, online: true, playing: true, server: { id: 'vice', name: 'Vice Nights', icon_url: null } },
      { ...lena, online: true, playing: false, server: null },
      { ...omar, online: false, playing: false, server: null },
    ],
    incoming: [kai],
    outgoing: [],
    blocked: [],
  };
  const views = new Map<string, ConversationView>([
    ['with-mara', { id: 'with-mara', kind: 'direct', name: null, owner_id: null, members: [you, mara], can_send: true, reason: null }],
    ['crew', { id: 'crew', kind: 'group', name: 'Weekend crew', owner_id: you.id, members: [you, mara, lena], can_send: true, reason: null }],
  ]);
  const said = new Map<string, Said[]>([
    ['with-mara', [{ id: 'm1', text: 'Are you on tonight?', from: mara, at: ago(MINUTES_PER_DAY) }, { id: 'm2', text: 'After eight', from: you, at: ago(5) }]],
    ['crew', [{ id: 'm3', text: 'Who drives?', from: lena, at: ago(30) }]],
  ]);
  const unread = new Map([['with-mara', 1]]);
  const tickets: TicketDetail[] = [
    { id: 't7', number: 7, subject: 'Server will not start', category: 'server', status: 'answered', username: you.username, created_at: ago(MINUTES_PER_DAY), updated_at: ago(30), messages: [
      { id: 'b1', staff: false, author: you.username, body: 'It stops at start.', created_at: ago(MINUTES_PER_DAY) },
      { id: 'b2', staff: true, author: null, body: 'Which version is it?', created_at: ago(30) },
    ] },
  ];
  const listeners = new Set<(event: unknown) => void>();
  const calls: string[] = [];
  let made = 0;
  const id = () => `made-${++made}`;

  const view = (conversation: string) => {
    const found = views.get(conversation);
    if (!found) throw new MemoryFailure(NOT_FOUND, 'not_found', 'not found');
    return found;
  };
  const ticket = (wanted: string) => {
    const found = tickets.find((candidate) => candidate.id === wanted);
    if (!found) throw new MemoryFailure(NOT_FOUND, 'not_found', 'not found');
    return found;
  };
  const say = (conversation: string, from: Person, text: string) => {
    const message = { id: id(), text, from, at: new Date().toISOString() };
    said.set(conversation, [...(said.get(conversation) ?? []), message]);
    for (const listener of listeners) listener({ type: 'message.new', channel_id: conversation, message: streamMessage(message) });
    return { id: message.id };
  };
  const changed = (conversation: string, change: Partial<ConversationView>) => {
    const next = { ...view(conversation), ...change };
    views.set(conversation, next);
    return next;
  };
  const byName = (wanted: string) => people.find((someone) => someone.id === wanted || someone.username === wanted);

  const answers: SocialApi = {
    friends: async () => structuredClone(friends),
    requestFriend: async (username) => {
      if (!byName(username)) throw new MemoryFailure(400, 'unknown_player', 'no player has that username');
      return { status: 'requested' };
    },
    acceptFriend: async (user) => {
      friends.incoming = friends.incoming.filter((someone) => someone.id !== user);
      friends.friends.push({ ...byName(user)!, online: false, playing: false, server: null });
    },
    removeFriend: async (user) => {
      friends.friends = friends.friends.filter((friend) => friend.id !== user);
      friends.incoming = friends.incoming.filter((someone) => someone.id !== user);
    },
    blockPerson: async (user) => {
      friends.friends = friends.friends.filter((friend) => friend.id !== user);
      friends.blocked.push(byName(user)!);
    },
    unblockPerson: async (user) => {
      friends.blocked = friends.blocked.filter((someone) => someone.id !== user);
    },
    profile: async (user): Promise<Profile> => {
      const someone = byName(user);
      if (!someone) throw new MemoryFailure(NOT_FOUND, 'not_found', 'not found');
      const friend = friends.friends.some((candidate) => candidate.id === someone.id) ? 'friends' : 'incoming';
      return { ...someone, joined: ago(100 * MINUTES_PER_DAY), staff: false, about: 'Racing most nights.', servers: [{ id: 'vice', name: 'Vice Nights', description: 'Races every hour.', region: 'US', online: true, players: 7, max_players: 32, icon_url: null }], assets: null, relation: { me: someone.id === you.id, friend, blocked: false, can_request: friend === 'incoming', can_message: friend === 'friends' } };
    },
    report: async () => undefined,
    chatToken: async () => ({ api_key: 'memory', user_id: you.id, token: 'memory', expires: 0, channel_type: 'romevi' }),
    conversation: async (conversation) => view(conversation),
    sendMessage: async (conversation, text) => say(conversation, you, text),
    markRead: async (conversation) => void unread.delete(conversation),
    startDirect: async (user) => ({ id: user === mara.id ? 'with-mara' : NOT_MADE_YET }),
    createGroup: async (name, members) => {
      const group = id();
      views.set(group, { id: group, kind: 'group', name, owner_id: you.id, members: [you, ...members.map((member) => byName(member)!)], can_send: true, reason: null });
      return { id: group };
    },
    renameGroup: async (group, name) => changed(group, { name }),
    addMembers: async (group, members) => changed(group, { members: [...view(group).members, ...members.map((member) => byName(member)!)] }),
    removeMember: async (group, user) => void changed(group, { members: view(group).members.filter((member) => member.id !== user) }),
    deleteGroup: async (group) => void views.delete(group),
    tickets: async () => [...tickets],
    ticket: async (wanted) => ticket(wanted),
    openTicket: async (subject, category, body) => {
      const opened: TicketDetail = { id: id(), number: tickets.length + 7, subject, category, status: 'open', username: you.username, created_at: ago(0), updated_at: ago(0), messages: [{ id: id(), staff: false, author: you.username, body, created_at: ago(0) }] };
      tickets.unshift(opened);
      return opened;
    },
    replyToTicket: async (wanted, body) => {
      const found = ticket(wanted);
      Object.assign(found, { status: 'open', updated_at: ago(0), messages: [...found.messages, { id: id(), staff: false, author: you.username, body, created_at: ago(0) }] });
      return structuredClone(found);
    },
    closeTicket: async (wanted) => structuredClone(Object.assign(ticket(wanted), { status: 'closed' })),
  };
  // Every call is written down, for the tests.
  const api = Object.fromEntries(
    Object.entries(answers).map(([name, call]) => [name, (...values: never[]) => (calls.push(name), (call as (...values: never[]) => unknown)(...values))]),
  ) as unknown as SocialApi;

  const chatClient = async (): Promise<ChatClient> => ({
    connectUser: async (_user, token) => void (await token()),
    disconnectUser: async () => listeners.clear(),
    queryChannels: async () => ({
      channels: [...views.values()].map((known) => ({
        channel: { id: known.id, kind: known.kind, name: known.name, owner: known.owner_id, created_at: ago(MINUTES_PER_DAY), last_message_at: said.get(known.id)?.at(-1)?.at },
        members: known.members.map((member) => ({ user: streamUser(member) })),
        messages: (said.get(known.id) ?? []).slice(-1).map(streamMessage),
        read: [{ user: { id: you.id }, unread_messages: unread.get(known.id) ?? 0 }],
      })),
    }),
    channel: (_type, conversation) => ({ query: async () => ({ messages: (said.get(conversation) ?? []).map(streamMessage) }) }),
    on: (listener) => {
      listeners.add(listener);
      return { unsubscribe: () => void listeners.delete(listener) };
    },
  });

  return { api, chatClient, calls, say };
}
