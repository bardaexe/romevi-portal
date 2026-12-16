// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { RequireRole } from '@/layouts/guards';
import { Inbox } from 'lucide-react';
import { useState } from 'react';
import { Card } from '@/components/ui/card';
import { Empty } from '@/components/ui/empty';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { cn } from '@/lib/cn';
import { useStaffTickets } from '@/lib/queries';
import { useTitle } from '@/lib/use-title';
import { TicketList } from './support';

const filters = [
  ['open', 'Waiting'],
  ['answered', 'Answered'],
  ['closed', 'Closed'],
  ['', 'All'],
] as const;

export function StaffTicketsPage() {
  return (
    <RequireRole role="support">
      <StaffTicketsPageInner />
    </RequireRole>
  );
}

function StaffTicketsPageInner() {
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
            className={cn('pressable h-8 cursor-pointer rounded-md px-3 text-secondary pointer-coarse:h-10', status === value ? 'bg-fill-4 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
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
