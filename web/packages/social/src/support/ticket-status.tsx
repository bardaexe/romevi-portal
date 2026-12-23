// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Badge } from '../ui/badge';
import type { Ticket } from '../api';
import { useText } from '../text';

export function TicketStatus({ status }: { status: Ticket['status'] }) {
  const text = useText();
  if (status === 'answered') return <Badge tone="accent">{text('support.status.answered')}</Badge>;
  if (status === 'closed') return <Badge>{text('support.status.closed')}</Badge>;
  return <Badge tone="warn">{text('support.status.open')}</Badge>;
}
