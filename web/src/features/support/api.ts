// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { socialKeys, type Ticket } from '@romevi/social';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

// The queue of tickets staff answer. A player's own tickets are the shared package's
// (`@romevi/social`), which refreshes everything under `socialKeys.tickets` when one changes.

export function useStaffTickets(status: string) {
  return useQuery({
    queryKey: [...socialKeys.tickets, 'staff', status],
    queryFn: ({ signal }) => api.get<Ticket[]>(`/support/staff/tickets${status ? `?status=${status}` : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}
