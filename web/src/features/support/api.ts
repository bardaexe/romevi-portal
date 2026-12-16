// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery, type QueryClient } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How often an open ticket looks for new replies. */
const TICKET_REFRESH_MS = 30_000;

// Support tickets: yours, and the queue staff answer.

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

export const supportKeys = {
  tickets: ['tickets'] as const,
  ticket: (id: string) => ['tickets', id] as const,
  /** Every filter of the staff queue. */
  staffTicketsAll: ['staff-tickets'] as const,
  staffTickets: (status: string) => ['staff-tickets', status] as const,
};

export function useTickets() {
  return useQuery({ queryKey: supportKeys.tickets, queryFn: ({ signal }) => api.get<Ticket[]>('/support/tickets', signal) });
}

export function useTicket(id: string) {
  return useQuery({
    queryKey: supportKeys.ticket(id),
    queryFn: ({ signal }) => api.get<TicketDetail>(`/support/tickets/${id}`, signal),
    enabled: id !== '',
    refetchInterval: TICKET_REFRESH_MS,
  });
}

export function useStaffTickets(status: string) {
  return useQuery({
    queryKey: supportKeys.staffTickets(status),
    queryFn: ({ signal }) => api.get<Ticket[]>(`/support/staff/tickets${status ? `?status=${status}` : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}

/** A ticket changed somewhere (an answer, a reply, closed): its lists are fetched again. */
export function ticketsChanged(queryClient: QueryClient) {
  void queryClient.invalidateQueries({ queryKey: supportKeys.tickets });
  void queryClient.invalidateQueries({ queryKey: supportKeys.staffTicketsAll });
}

export function createTicket(subject: string, category: string, body: string) {
  return api.post<TicketDetail>('/support/tickets', { subject, category, body });
}

export function replyToTicket(id: string, body: string) {
  return api.post<TicketDetail>(`/support/tickets/${id}/messages`, { body });
}

export function closeTicket(id: string) {
  return api.post<TicketDetail>(`/support/tickets/${id}/close`);
}
