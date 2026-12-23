// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Logo } from '../ui/logo';
import { Button } from '../ui/button';
import { Card } from '../ui/card';
import { Textarea } from '../ui/input';
import { Skeleton } from '../ui/skeleton';
import { classNames } from '../lib/class-names';
import { dateTime } from '../lib/format';
import type { TicketDetail } from '../api';
import { PlaceLink, useSocial } from '../host';
import { socialKeys, ticketsChanged, useTicket } from '../queries';
import { useText } from '../text';
import { BODY_MAX } from './support';
import { TicketStatus } from './ticket-status';

/** One ticket: what was said, and the reply. `onLoaded` hears the ticket, for the page's title. */
export function Ticket({ id, onLoaded }: { id: string; onLoaded?: (ticket: TicketDetail | undefined) => void }) {
  const text = useText();
  const { api, me, locale } = useSocial();
  const ticket = useTicket(id);
  const queryClient = useQueryClient();
  const [body, setBody] = useState('');
  useEffect(() => onLoaded?.(ticket.data), [onLoaded, ticket.data]);

  const done = (updated: TicketDetail) => {
    queryClient.setQueryData(socialKeys.ticket(id), updated);
    ticketsChanged(queryClient);
  };
  const reply = useMutation({
    mutationFn: () => api.replyToTicket(id, body),
    onSuccess: (updated) => {
      setBody('');
      done(updated);
    },
  });
  const close = useMutation({ mutationFn: () => api.closeTicket(id), onSuccess: done });

  if (ticket.isPending) return <Skeleton className="h-96 w-full" />;
  if (!ticket.data) return <p className="text-fg-3">{text('support.missing')}</p>;
  const loaded = ticket.data;
  const staff = !!me?.staff;
  const queue = staff && me?.username !== loaded.username;

  return (
    <div>
      <PlaceLink place={{ kind: 'tickets', queue }} className="mb-6 inline-flex items-center gap-1.5 pt-6 text-body text-fg-3 hover:text-fg lg:pt-0">
        <ArrowLeft className="size-4 rtl:rotate-180" /> {queue ? text('support.queue') : text('support.title')}
      </PlaceLink>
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
                <span className="font-medium">{message.staff ? (message.author ? text('support.staffAuthor', { name: message.author }) : text('support.staffUnnamed')) : <bdi>@{message.author ?? loaded.username}</bdi>}</span>
                <span className="text-fg-4">{dateTime(message.created_at, locale)}</span>
              </div>
              <p className="text-body leading-relaxed whitespace-pre-wrap break-words text-fg/90 select-text rtl:[unicode-bidi:plaintext]">{message.body}</p>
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
          <Textarea aria-label={text('support.reply')} placeholder={text('support.replyPlaceholder')} value={body} onChange={(e) => setBody(e.target.value)} maxLength={BODY_MAX} />
          <div className="mt-3 flex justify-between gap-2">
            {loaded.status !== 'closed' ? (
              <Button variant="ghost" onClick={() => close.mutate()} loading={close.isPending}>
                {text('support.close')}
              </Button>
            ) : (
              <span />
            )}
            <Button type="submit" variant="primary" loading={reply.isPending} disabled={!body.trim()}>
              {text('support.sendReply')}
            </Button>
          </div>
        </form>
      )}
    </div>
  );
}
