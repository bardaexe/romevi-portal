// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useState, type FormEvent } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Field, Input, Textarea } from '@/ui/input';
import { blockMod, KINDS, modKeys, type Kind, type NewBlock } from '../api';

/** The most characters of each field (the API checks them). */
const NAME_MAX = 100;
const WHY_MAX = 200;
const REASON_MAX = 1000;

/** What the form begins with: from a report, or empty. */
export const EMPTY: NewBlock = { kind: 'file', value: '', name: '', why: '', reason: '' };

export function BlockForm({ draft }: { draft: NewBlock }) {
  const queryClient = useQueryClient();
  const [entry, setEntry] = useState(draft);
  const set = (change: Partial<NewBlock>) => setEntry((now) => ({ ...now, ...change }));
  const block = useMutation({
    mutationFn: () => blockMod(entry),
    onSuccess: () => {
      toast.success('Blocked on every server.');
      setEntry(EMPTY);
      return queryClient.invalidateQueries({ queryKey: modKeys.blocks });
    },
  });
  const complete = [entry.value, entry.name, entry.why, entry.reason].every((text) => text.trim());
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (complete) block.mutate();
  };
  const asked = KINDS.find((one) => one.kind === entry.kind)!;
  return (
    <Card>
      <form onSubmit={submit} className="flex flex-col gap-4 px-5 py-4">
        <KindChoice value={entry.kind} onChange={(kind) => set({ kind, value: '' })} />
        <Field label={asked.value} hint={asked.hint}>
          {(props) => <Input {...props} value={entry.value} onChange={(event) => set({ value: event.target.value })} />}
        </Field>
        <Field label="Name">{(props) => <Input {...props} value={entry.name} maxLength={NAME_MAX} onChange={(event) => set({ name: event.target.value })} />}</Field>
        <Field label="What players and server owners read" hint="One plain sentence, such as: It steals passwords.">
          {(props) => <Input {...props} value={entry.why} maxLength={WHY_MAX} onChange={(event) => set({ why: event.target.value })} />}
        </Field>
        <Field label="Reason for the staff" hint="Kept with your name. Players and server owners do not see it.">
          {(props) => <Textarea {...props} value={entry.reason} maxLength={REASON_MAX} onChange={(event) => set({ reason: event.target.value })} />}
        </Field>
        <Button type="submit" variant="danger-solid" className="self-start" disabled={!complete} loading={block.isPending}>
          Block on every server
        </Button>
      </form>
    </Card>
  );
}

function KindChoice({ value, onChange }: { value: Kind; onChange: (kind: Kind) => void }) {
  const group = useId();
  return (
    <fieldset className="flex flex-wrap gap-x-5 gap-y-1">
      <legend className="mb-1.5 text-secondary font-medium text-fg-2">What to block</legend>
      {KINDS.map(({ kind, label }) => (
        <label key={kind} className="flex h-9 cursor-pointer items-center gap-2 text-body text-fg-2 hover:text-fg">
          <input type="radio" name={group} value={kind} checked={value === kind} onChange={() => onChange(kind)} className="size-3.5 accent-[var(--color-accent)]" />
          {label}
        </label>
      ))}
    </fieldset>
  );
}
