// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Logo } from '@/ui/brand';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Textarea } from '@/ui/input';
import { Skeleton } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { dateTime } from '@/lib/format';
import { useTitle } from '@/lib/use-title';
import { hasRole, useMe } from '@/features/session';
import { closeTicket, replyToTicket, supportKeys, ticketsChanged, useTicket, type TicketDetail } from '../api';
import { TicketStatus } from '../components/ticket-status';

export function TicketPage() {
  const { id = '' } = useParams();
  const { data: me } = useMe();
  const ticket = useTicket(id);
  const queryClient = useQueryClient();
  const [body, setBody] = useState('');
  useTitle(ticket.data ? `#${ticket.data.number}` : 'Ticket');

  const done = (updated: TicketDetail) => {
    queryClient.setQueryData(supportKeys.ticket(id), updated);
    ticketsChanged(queryClient);
  };
  const reply = useMutation({
    mutationFn: () => replyToTicket(id, body),
    onSuccess: (updated) => {
      setBody('');
      done(updated);
    },
  });
  const close = useMutation({ mutationFn: () => closeTicket(id), onSuccess: done });

  if (ticket.isPending) return <Skeleton className="h-96 w-full" />;
  if (!ticket.data) return <p className="text-fg-3">This ticket does not exist.</p>;
  const loaded = ticket.data;
  const staff = hasRole(me, 'support');
  const mine = me?.username === loaded.username;

  return (
    <div>
      <Link to={staff && !mine ? '/staff/tickets' : '/support'} className="mb-6 inline-flex items-center gap-1.5 pt-6 text-body text-fg-3 hover:text-fg lg:pt-0">
        <ArrowLeft className="size-4" /> {staff && !mine ? 'Support queue' : 'Support'}
      </Link>
      <div className="mb-6 flex flex-wrap items-center gap-3">
        <span className="font-mono text-body text-fg-4">#{loaded.number}</span>
        <h1 className="min-w-0 text-xl font-semibold tracking-tight break-words">{loaded.subject}</h1>
        <TicketStatus status={loaded.status} />
      </div>
      <ol className="flex flex-col gap-3">
        {loaded.messages.map((message) => (
          <li key={message.id}>
            <Card className={classNames('p-4', message.staff && 'border-accent/25 bg-accent/[0.04]')}>
              <div className="mb-2 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-secondary">
                {message.staff ? <Logo className="h-4 w-auto" /> : null}
                <span className="font-medium">{message.staff ? (message.author ? `${message.author} (staff)` : 'ROME VI Support') : `@${message.author ?? loaded.username}`}</span>
                <span className="text-fg-4">{dateTime(message.created_at)}</span>
              </div>
              <p className="text-body leading-relaxed whitespace-pre-wrap break-words text-fg/90">{message.body}</p>
            </Card>
          </li>
        ))}
      </ol>
      {(loaded.status !== 'closed' || staff) && (
        <form
          className="mt-6"
          onSubmit={(e) => {
            e.preventDefault();
            reply.mutate();
          }}
        >
          <Textarea aria-label="Reply" placeholder="Write a reply" value={body} onChange={(e) => setBody(e.target.value)} maxLength={10000} />
          <div className="mt-3 flex justify-between gap-2">
            {loaded.status !== 'closed' ? (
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
