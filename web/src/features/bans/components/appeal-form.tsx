// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Field, Input, Textarea } from '@/ui/input';
import { ApiError } from '@/lib/api';
import { sentence } from '@/lib/feedback';
import { useFileAppeal, type Appeal } from '../api';
import { APPEAL_MAX, APPEAL_MIN, next } from '../words';

/** Why an appeal was not taken, for the player. */
function refusal(error: unknown): string {
  if (!(error instanceof ApiError)) return 'That did not work. Try again.';
  if (error.status === 404) return 'There is no ban from every server with this number that you can appeal. Check the number in the message that refused you.';
  return sentence(error.message);
}

/**
 * An appeal to a ban from every server. The number comes from the message that refused the player,
 * who may not be the banned one: their PC can be.
 */
export function AppealForm({ appeals, number, onNumber }: { appeals: Appeal[]; number: string; onNumber: (number: string) => void }) {
  const [body, setBody] = useState('');
  const file = useFileAppeal();
  const ban = /^\d{1,15}$/.test(number.trim()) ? Number(number.trim()) : null;
  const step = ban === null ? 'appeal' : next(appeals, ban);
  const length = body.trim().length;
  const blocked = step === 'waiting' || step === 'done';

  return (
    <form
      className="flex flex-col gap-4 px-5 py-4"
      onSubmit={(e) => {
        e.preventDefault();
        if (ban === null) return;
        file.mutate(
          { ban, body: body.trim(), new_facts: step === 'new_facts' },
          {
            onSuccess: () => {
              setBody('');
              toast.success('Your appeal was sent. A person will read it.');
            },
          },
        );
      }}
    >
      <Field label="Case number" hint="It is in the message that refused you.">
        {(props) => <Input {...props} inputMode="numeric" className="max-w-40 font-mono" value={number} onChange={(e) => onNumber(e.target.value)} required />}
      </Field>
      {blocked ? (
        <p className="text-body text-fg-2">{step === 'waiting' ? 'Your appeal to this ban is still being read. The answer appears below.' : 'You have appealed this ban twice, and both appeals were answered.'}</p>
      ) : (
        <>
          <Field
            label={step === 'new_facts' ? 'What is new' : 'Your appeal'}
            hint={
              step === 'new_facts'
                ? 'Your first appeal was answered. You can appeal once more if there is something new: say what it is.'
                : 'Say in your own words what happened. If you bought the PC used, or share it with someone, say so.'
            }
            error={file.isError ? refusal(file.error) : null}
            aside={<span className="text-caption text-fg-4 tabular-nums">{`${length} of ${APPEAL_MAX}`}</span>}
          >
            {(props) => <Textarea {...props} className="min-h-40" value={body} onChange={(e) => setBody(e.target.value)} maxLength={APPEAL_MAX} required />}
          </Field>
          <div>
            <Button type="submit" variant="primary" loading={file.isPending} disabled={ban === null || length < APPEAL_MIN}>
              Send appeal
            </Button>
            {length > 0 && length < APPEAL_MIN && <span className="ml-3 text-caption text-fg-3">{`At least ${APPEAL_MIN} characters.`}</span>}
          </div>
        </>
      )}
    </form>
  );
}
