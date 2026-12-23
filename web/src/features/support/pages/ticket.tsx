// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { TicketDetail } from '@romevi/social';
import { Ticket } from '@romevi/social/support';
import { useState } from 'react';
import { useParams } from 'react-router';
import { useTitle } from '@/lib/use-title';

export function TicketPage() {
  const { id = '' } = useParams();
  const [ticket, setTicket] = useState<TicketDetail>();
  useTitle(ticket ? `#${ticket.number}` : 'Ticket');
  return <Ticket id={id} onLoaded={setTicket} />;
}
