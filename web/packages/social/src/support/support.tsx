// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LifeBuoy, Plus } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { Button } from '../ui/button';
import { Card } from '../ui/card';
import { Dialog } from '../ui/dialog';
import { Empty } from '../ui/empty';
import { Field, Input, Textarea } from '../ui/input';
import { SkeletonRows } from '../ui/skeleton';
import { useSocial } from '../host';
import { socialKeys, useTickets } from '../queries';
import { useText } from '../text';
import { CATEGORIES, TicketList } from './ticket-list';

/** The fewest and the most characters of a ticket's subject, and the most in one message. */
const SUBJECT_MIN = 3;
const SUBJECT_MAX = 120;
export const BODY_MAX = 10_000;

/** Your tickets, and the form for a new one. `header` draws the view's top around the button. */
export function Support({ header }: { header: (newTicket: ReactNode) => ReactNode }) {
  const text = useText();
  const { api, open: go } = useSocial();
  const queryClient = useQueryClient();
  const tickets = useTickets();
  const [open, setOpen] = useState(false);
  const [subject, setSubject] = useState('');
  const [category, setCategory] = useState<string>('server');
  const [body, setBody] = useState('');

  const create = useMutation({
    mutationFn: () => api.openTicket(subject, category, body),
    onSuccess: (ticket) => {
      queryClient.invalidateQueries({ queryKey: socialKeys.tickets });
      go({ kind: 'ticket', id: ticket.id });
    },
  });

  const newButton = (
    <Button variant="primary" onClick={() => setOpen(true)}>
      <Plus className="size-4" /> {text('support.newTicket')}
    </Button>
  );

  return (
    <>
      {header(newButton)}
      {tickets.isPending ? (
        <SkeletonRows />
      ) : tickets.data?.length ? (
        <TicketList tickets={tickets.data} />
      ) : (
        <Card>
          <Empty icon={LifeBuoy} title={text('support.empty')} action={newButton}>
            {text('support.emptyText')}
          </Empty>
        </Card>
      )}
      <Dialog
        open={open}
        onOpenChange={setOpen}
        title={text('support.newTicket')}
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>{text('actions.cancel')}</Button>
            <Button variant="primary" type="submit" form="new-ticket" loading={create.isPending} disabled={subject.trim().length < SUBJECT_MIN || !body.trim()}>
              {text('support.send')}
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
          <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label={text('support.about')}>
            {CATEGORIES.map(([value, key]) => (
              <button
                key={value}
                type="button"
                role="radio"
                aria-checked={category === value}
                onClick={() => setCategory(value)}
                className={`pressable h-8 cursor-pointer rounded-md border px-3 text-secondary pointer-coarse:h-10 ${category === value ? 'border-transparent bg-fill-4 font-medium text-fg' : 'border-line text-fg-3 hover:bg-fill-2 hover:text-fg'}`}
              >
                {text(key)}
              </button>
            ))}
          </div>
          <Field label={text('support.subject')}>{(props) => <Input {...props} value={subject} onChange={(e) => setSubject(e.target.value)} maxLength={SUBJECT_MAX} autoFocus />}</Field>
          <Field label={text('support.body')} hint={text('support.bodyHint')}>
            {(props) => <Textarea {...props} value={body} onChange={(e) => setBody(e.target.value)} maxLength={BODY_MAX} className="min-h-36" />}
          </Field>
        </form>
      </Dialog>
    </>
  );
}
