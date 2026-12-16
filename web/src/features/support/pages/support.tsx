// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LifeBuoy, Plus } from 'lucide-react';
import { useState } from 'react';
import { useNavigate } from 'react-router';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Dialog } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { Field, Input, Textarea } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { createTicket, supportKeys, useTickets } from '../api';
import { categories, TicketList } from '../components/ticket-list';

/** The shortest subject a ticket takes. */
const MIN_SUBJECT_LENGTH = 3;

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
    mutationFn: () => createTicket(subject, category, body),
    onSuccess: (ticket) => {
      queryClient.invalidateQueries({ queryKey: supportKeys.tickets });
      navigate(`/support/${ticket.id}`);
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
            <Button variant="primary" type="submit" form="new-ticket" loading={create.isPending} disabled={subject.trim().length < MIN_SUBJECT_LENGTH || !body.trim()}>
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
          <Field label="Subject">{(props) => <Input {...props} value={subject} onChange={(e) => setSubject(e.target.value)} maxLength={120} autoFocus />}</Field>
          <Field label="What happened?" hint="Server names, times and error messages help us answer faster.">
            {(props) => <Textarea {...props} value={body} onChange={(e) => setBody(e.target.value)} maxLength={10000} className="min-h-36" />}
          </Field>
        </form>
      </Dialog>
    </>
  );
}
