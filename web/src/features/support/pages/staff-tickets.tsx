// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Inbox } from 'lucide-react';
import { useState } from 'react';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { classNames } from '@/lib/class-names';
import { useTitle } from '@/lib/use-title';
import { useStaffTickets } from '../api';
import { TicketList } from '../components/ticket-list';

const filters = [
  ['open', 'Waiting'],
  ['answered', 'Answered'],
  ['closed', 'Closed'],
  ['', 'All'],
] as const;

/** The staff's queue of tickets (the router lets only support staff in). */
export function StaffTicketsPage() {
  useTitle('Support queue');
  const [status, setStatus] = useState<string>('open');
  const tickets = useStaffTickets(status);
  return (
    <>
      <PageHeader title="Support queue" description="Oldest waiting first. Replies are signed as ROME VI Support." />
      <div className="mb-4 flex gap-1.5">
        {filters.map(([value, label]) => (
          <button
            key={label}
            onClick={() => setStatus(value)}
            className={classNames('pressable h-8 cursor-pointer rounded-md px-3 text-secondary pointer-coarse:h-10', status === value ? 'bg-fill-4 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
          >
            {label}
          </button>
        ))}
      </div>
      {tickets.isPending ? (
        <SkeletonRows />
      ) : tickets.data?.length ? (
        <TicketList tickets={tickets.data} showUser />
      ) : (
        <Card>
          <Empty icon={Inbox} title="Nothing here">The queue is clear.</Empty>
        </Card>
      )}
    </>
  );
}
