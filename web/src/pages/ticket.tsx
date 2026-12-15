// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Logo } from '@/components/brand';
import { TicketStatus } from '@/components/ticket-status';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Textarea } from '@/components/ui/input';
import { Skeleton } from '@/components/ui/skeleton';
import { api } from '@/lib/api';
import { cn } from '@/lib/cn';
import { dateTime } from '@/lib/format';
import { hasRole, keys, useMe, useTicket } from '@/lib/queries';
import type { TicketDetail } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

export function TicketPage() {
  const { id = '' } = useParams();
  const { data: me } = useMe();
  const ticket = useTicket(id);
  const queryClient = useQueryClient();
  const [body, setBody] = useState('');
  useTitle(ticket.data ? `#${ticket.data.number}` : 'Ticket');

  const done = (t: TicketDetail) => {
    queryClient.setQueryData(keys.ticket(id), t);
    queryClient.invalidateQueries({ queryKey: keys.tickets });
    queryClient.invalidateQueries({ queryKey: ['staff-tickets'] });
  };
  const reply = useMutation({
    mutationFn: () => api.post<TicketDetail>(`/support/tickets/${id}/messages`, { body }),
    onSuccess: (t) => {
      setBody('');
      done(t);
    },
  });
  const close = useMutation({ mutationFn: () => api.post<TicketDetail>(`/support/tickets/${id}/close`), onSuccess: done });

  if (ticket.isPending) return <Skeleton className="h-96 w-full" />;
  if (!ticket.data) return <p className="text-fg-3">This ticket does not exist.</p>;
  const t = ticket.data;
  const staff = hasRole(me, 'support');
  const mine = me?.username === t.username;

  return (
    <div>
      <Link to={staff && !mine ? '/staff/tickets' : '/support'} className="mb-6 inline-flex items-center gap-1.5 pt-6 text-body text-fg-3 hover:text-fg lg:pt-0">
        <ArrowLeft className="size-4" /> {staff && !mine ? 'Support queue' : 'Support'}
      </Link>
      <div className="mb-6 flex flex-wrap items-center gap-3">
        <span className="font-mono text-body text-fg-4">#{t.number}</span>
        <h1 className="min-w-0 text-xl font-semibold tracking-tight break-words">{t.subject}</h1>
        <TicketStatus status={t.status} />
      </div>
      <ol className="flex flex-col gap-3">
        {t.messages.map((m) => (
          <li key={m.id}>
            <Card className={cn('p-4', m.staff && 'border-accent/25 bg-accent/[0.04]')}>
              <div className="mb-2 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-secondary">
                {m.staff ? <Logo className="h-4 w-auto" /> : null}
                <span className="font-medium">{m.staff ? (m.author ? `${m.author} (staff)` : 'ROME VI Support') : `@${m.author ?? t.username}`}</span>
                <span className="text-fg-4">{dateTime(m.created_at)}</span>
              </div>
              <p className="text-body leading-relaxed whitespace-pre-wrap break-words text-fg/90">{m.body}</p>
            </Card>
          </li>
        ))}
      </ol>
      {(t.status !== 'closed' || staff) && (
        <form
          className="mt-6"
          onSubmit={(e) => {
            e.preventDefault();
            reply.mutate();
          }}
        >
          <Textarea aria-label="Reply" placeholder="Write a reply" value={body} onChange={(e) => setBody(e.target.value)} maxLength={10000} />
          <div className="mt-3 flex justify-between gap-2">
            {t.status !== 'closed' ? (
              <Button variant="ghost" onClick={() => close.mutate()} loading={close.isPending}>
                Close ticket
              </Button>
            ) : (
              <span />
            )}
            <Button type="submit" variant="primary" loading={reply.isPending} disabled={!body.trim()}>
              Send reply
            </Button>
          </div>
        </form>
      )}
    </div>
  );
}
