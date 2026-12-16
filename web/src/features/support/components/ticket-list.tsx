// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronRight } from 'lucide-react';
import { Link } from 'react-router';
import { ago } from '@/lib/format';
import { Card } from '@/ui/card';
import type { Ticket } from '../api';
import { TicketStatus } from './ticket-status';

/** What a ticket is about: the API's code and how it reads. */
export const categories = [
  ['server', 'A server'],
  ['asset', 'An asset'],
  ['account', 'My account'],
  ['billing', 'Billing'],
  ['bug', 'A bug'],
  ['other', 'Something else'],
] as const;

export function TicketList({ tickets, showUser }: { tickets: Ticket[]; showUser?: boolean }) {
  return (
    <Card className="divide-y divide-line overflow-hidden">
      {tickets.map((t) => (
        <Link key={t.id} to={`/support/${t.id}`} className="group flex items-center gap-3 px-4 py-4 transition-colors duration-150 hover:bg-fill-1 sm:gap-4 sm:px-5">
          <span className="tabular-nums w-9 shrink-0 font-mono text-caption text-fg-4 sm:w-12">#{t.number}</span>
          <div className="min-w-0 flex-1">
            <div className="truncate font-medium">{t.subject}</div>
            <div className="mt-0.5 text-secondary text-fg-3">
              {showUser && <>@{t.username} · </>}
              {categories.find(([c]) => c === t.category)?.[1] ?? t.category} · updated {ago(t.updated_at)}
            </div>
          </div>
          <TicketStatus status={t.status} />
          <ChevronRight className="size-4 text-fg-4 group-hover:text-fg-3" />
        </Link>
      ))}
    </Card>
  );
}
