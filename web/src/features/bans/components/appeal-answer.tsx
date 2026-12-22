// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { CardBody } from '@/ui/card';
import { Field, Textarea } from '@/ui/input';
import { classNames } from '@/lib/class-names';
import { hasRole, useMe } from '@/features/session';
import { useDecide, useStaff, type BanDetail, type Outcome, type QueuedAppeal } from '../api';
import { ANSWERS } from '../words';
import { BanParts } from './ban-parts';

/** The most characters in a reply (the service checks it too). */
const REPLY_MAX = 2000;

/** The most characters in the reason for an admin (the service checks it too). */
const REASON_MAX = 2000;

function Choice({ choice, name, checked, disabled, onChoose }: { choice: (typeof ANSWERS)[number]; name: string; checked: boolean; disabled: boolean; onChoose: () => void }) {
  return (
    <label className={classNames('flex cursor-pointer gap-3 rounded-md border px-3 py-2.5', checked ? 'border-accent/60 bg-accent/[0.06]' : 'border-line', disabled && 'pointer-events-none opacity-45')}>
      <input type="radio" name={name} className="mt-1 accent-accent" checked={checked} disabled={disabled} onChange={onChoose} />
      <span>
        <span className="block text-body font-medium text-fg">{choice.label}</span>
        <span className="block text-caption text-fg-3">{choice.hint}</span>
      </span>
    </label>
  );
}

/**
 * The answer to an appeal: what happens to the ban, and what the player reads. A reviewer turns an
 * appeal down; any other answer they only prepare, with a reason, for an admin to confirm.
 */
export function AppealAnswer({ appeal, onClose }: { appeal: QueuedAppeal; onClose: () => void }) {
  const ban = useStaff<BanDetail>(`/bans/${appeal.ban_id}`);
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [chosen, setChosen] = useState<string[]>([]);
  const [reply, setReply] = useState('');
  const [reason, setReason] = useState('');
  const admin = hasRole(useMe().data, 'admin');
  const prepares = !admin && outcome !== null && outcome !== 'upheld';
  const decide = useDecide(() => {
    toast.success(prepares ? 'An admin can confirm it now.' : 'The player can read your answer now.');
    onClose();
  });
  // Someone refused for their PC only: their appeal can free the PC, never the banned account.
  const pcOnly = ban.data !== undefined && ban.data.account !== appeal.account_id;
  const ready = outcome !== null && reply.trim() !== '' && (outcome !== 'split' || chosen.length > 0) && (!prepares || reason.trim() !== '');
  return (
    <form
      className="border-t border-line"
      onSubmit={(e) => {
        e.preventDefault();
        const answer = { outcome, reply: reply.trim(), identifiers: outcome === 'split' ? chosen : [] };
        if (prepares) decide.mutate({ path: `/appeals/${appeal.id}/prepare`, body: { ...answer, reason: reason.trim() } });
        else decide.mutate({ path: `/appeals/${appeal.id}/decide`, body: answer });
      }}
    >
      <CardBody className="space-y-4">
        {pcOnly && <p className="text-body text-fg-2">This is not the banned account: it was refused for the PC it plays on. You can free the PC, not the account.</p>}
        <fieldset>
          <legend className="mb-1.5 text-secondary font-medium text-fg-2">What happens to the ban</legend>
          <div className="grid gap-2 sm:grid-cols-2">
            {ANSWERS.map((choice) => (
              <Choice
                key={choice.outcome}
                choice={choice}
                name={`outcome-${appeal.id}`}
                checked={outcome === choice.outcome}
                disabled={pcOnly && choice.outcome === 'lifted'}
                onChoose={() => setOutcome(choice.outcome)}
              />
            ))}
          </div>
        </fieldset>
      </CardBody>
      {outcome === 'split' && ban.data && <BanParts ban={ban.data} chosen={chosen} onChange={setChosen} />}
      <CardBody className="space-y-4">
        <Field label="Your answer" hint="The player reads exactly this. Do not say how anything was found.">
          {(props) => <Textarea {...props} value={reply} onChange={(e) => setReply(e.target.value)} maxLength={REPLY_MAX} required />}
        </Field>
        {prepares && (
          <Field label="Why" hint="For the admin who confirms it. The player never sees it.">
            {(props) => <Textarea {...props} value={reason} onChange={(e) => setReason(e.target.value)} maxLength={REASON_MAX} required />}
          </Field>
        )}
        <div className="flex gap-2">
          <Button type="submit" variant="primary" disabled={!ready} loading={decide.isPending}>
            {prepares ? 'Ask an admin to confirm' : 'Send answer'}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
        </div>
      </CardBody>
    </form>
  );
}
