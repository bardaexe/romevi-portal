// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ChevronRight, LifeBuoy, Plus } from 'lucide-react';
import { useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { TicketStatus } from '@/components/ticket-status';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Dialog } from '@/components/ui/dialog';
import { Empty } from '@/components/ui/empty';
import { Field, Input, Textarea } from '@/components/ui/input';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { api } from '@/lib/api';
import { ago } from '@/lib/format';
import { keys, useTickets } from '@/lib/queries';
import type { Ticket, TicketDetail } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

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

export function SupportPage() {
  useTitle('Support');
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const tickets = useTickets();
  const [open, setOpen] = useState(false);
  const [subject, setSubject] = useState('');
  const [category, setCategory] = useState<string>('server');
  const [body, setBody] = useState('');

  const create = useMutation({
    mutationFn: () => api.post<TicketDetail>('/support/tickets', { subject, category, body }),
    onSuccess: (t) => {
      queryClient.invalidateQueries({ queryKey: keys.tickets });
      navigate(`/support/${t.id}`);
    },
  });

  const newButton = (
    <Button variant="primary" onClick={() => setOpen(true)}>
      <Plus className="size-4" /> New ticket
    </Button>
  );

  return (
    <>
      <PageHeader title="Support" description="Ask us anything about your servers, assets or account. We answer here." action={newButton} />
      {tickets.isPending ? (
        <SkeletonRows />
      ) : tickets.data?.length ? (
        <TicketList tickets={tickets.data} />
      ) : (
        <Card>
          <Empty icon={LifeBuoy} title="No tickets" action={newButton}>
            When something is not working, open a ticket and we will reply here.
          </Empty>
        </Card>
      )}
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title="New ticket"
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>Cancel</Button>
            <Button variant="primary" type="submit" form="new-ticket" loading={create.isPending} disabled={subject.trim().length < 3 || !body.trim()}>
              Send
            </Button>
          </>
        }
      >
        <form
          id="new-ticket"
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            create.mutate();
          }}
        >
          <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label="What is it about?">
            {categories.map(([value, label]) => (
              <button
                key={value}
                type="button"
                role="radio"
                aria-checked={category === value}
                onClick={() => setCategory(value)}
                className={`pressable h-8 cursor-pointer rounded-md border px-3 text-secondary pointer-coarse:h-10 ${category === value ? 'border-transparent bg-fill-4 font-medium text-fg' : 'border-line text-fg-3 hover:bg-fill-2 hover:text-fg'}`}
              >
                {label}
              </button>
            ))}
          </div>
          <Field label="Subject">{(p) => <Input {...p} value={subject} onChange={(e) => setSubject(e.target.value)} maxLength={120} autoFocus />}</Field>
          <Field label="What happened?" hint="Server names, times and error messages help us answer faster.">
            {(p) => <Textarea {...p} value={body} onChange={(e) => setBody(e.target.value)} maxLength={10000} className="min-h-36" />}
          </Field>
        </form>
      </Dialog>
    </>
  );
}
