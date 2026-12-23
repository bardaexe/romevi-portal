// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ChatToken, ConversationView, Friends, Profile, SocialApi, TicketDetail, Ticket } from '@romevi/social';
import { api } from '@/lib/api';

/** Friends, messages, profiles and tickets (`@romevi/social`) over the portal's own session. */
export const socialApi: SocialApi = {
  friends: (signal) => api.get<Friends>('/friends', signal),
  requestFriend: (username) => api.post<{ status: 'requested' | 'friends' }>('/friends/requests', { username }),
  acceptFriend: (user) => api.post(`/friends/${user}/accept`),
  removeFriend: (user) => api.delete(`/friends/${user}`),
  blockPerson: (user) => api.put(`/friends/${user}/block`, {}),
  unblockPerson: (user) => api.delete(`/friends/${user}/block`),
  profile: (user, signal) => api.get<Profile>(`/users/${encodeURIComponent(user)}`, signal),
  report: (kind, target, reason, details) => api.post('/reports', { kind, target, reason, details }),

  chatToken: () => api.get<ChatToken>('/chat/token'),
  conversation: (id, signal) => api.get<ConversationView>(`/chat/conversations/${id}`, signal),
  sendMessage: (conversation, text) => api.post<{ id: string }>(`/chat/conversations/${conversation}/messages`, { text }),
  markRead: (conversation) => api.post(`/chat/conversations/${conversation}/read`),
  startDirect: (user) => api.post<{ id: string }>('/chat/direct', { user }),
  createGroup: (name, members) => api.post<{ id: string }>('/chat/groups', { name, members }),
  renameGroup: (group, name) => api.patch<ConversationView>(`/chat/groups/${group}`, { name }),
  addMembers: (group, members) => api.post<ConversationView>(`/chat/groups/${group}/members`, { members }),
  removeMember: (group, user) => api.delete(`/chat/groups/${group}/members/${user}`),
  deleteGroup: (group) => api.delete(`/chat/groups/${group}`),

  tickets: (signal) => api.get<Ticket[]>('/support/tickets', signal),
  ticket: (id, signal) => api.get<TicketDetail>(`/support/tickets/${id}`, signal),
  openTicket: (subject, category, body) => api.post<TicketDetail>('/support/tickets', { subject, category, body }),
  replyToTicket: (id, body) => api.post<TicketDetail>(`/support/tickets/${id}/messages`, { body }),
  closeTicket: (id) => api.post<TicketDetail>(`/support/tickets/${id}/close`),
};
