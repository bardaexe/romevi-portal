// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Badge } from './ui/badge';
import type { Ticket } from '@/lib/types';

export function TicketStatus({ status }: { status: Ticket['status'] }) {
  if (status === 'answered') return <Badge tone="accent">Answered</Badge>;
  if (status === 'closed') return <Badge>Closed</Badge>;
  return <Badge tone="warn">Open</Badge>;
}
