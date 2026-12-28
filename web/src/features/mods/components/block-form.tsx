// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState, type FormEvent } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Field, Input, Textarea } from '@/ui/input';
import { blockMod, modKeys, type NewBlock, type Reason } from '../api';
import { Reasons } from './reasons';

/** The most characters in a mod's name, and in a reason (the API checks both). */
const NAME_MAX = 100;
const REASON_MAX = 1000;
const SHA256 = /^[0-9a-f]{64}$/i;

/** What the form begins with: from a report, or empty. */
export interface Draft {
  name: string;
  target: string;
}

/** One field takes a file's SHA-256, a mod's key or its repository's address. */
export function blockOf(target: string, name: string, why: Reason, reason: string): NewBlock {
  const what = target.trim();
  return { ...(SHA256.test(what) ? { sha256: what } : { mod: what }), name: name.trim(), why, reason: reason.trim() };
}

export function BlockForm({ draft }: { draft: Draft }) {
  const queryClient = useQueryClient();
  const [target, setTarget] = useState(draft.target);
  const [name, setName] = useState(draft.name);
  const [why, setWhy] = useState<Reason | null>(null);
  const [reason, setReason] = useState('');
  const block = useMutation({
    mutationFn: (entry: NewBlock) => blockMod(entry),
    onSuccess: () => {
      toast.success('Blocked on every server.');
      setTarget('');
      setName('');
      setWhy(null);
      setReason('');
      return queryClient.invalidateQueries({ queryKey: modKeys.blocks });
    },
  });
  const complete = target.trim() && name.trim() && why && reason.trim();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (complete) block.mutate(blockOf(target, name, why, reason));
  };
  return (
    <Card>
      <form onSubmit={submit} className="flex flex-col gap-4 px-5 py-4">
        <Field label="File or mod" hint="A SHA-256 blocks that one file, also inside a package. github:owner/repository (or gitlab:, codeberg:, vicemods:, keystone:, or the repository's address) blocks every version.">
          {(props) => <Input {...props} value={target} onChange={(event) => setTarget(event.target.value)} />}
        </Field>
        <Field label="Name">{(props) => <Input {...props} value={name} maxLength={NAME_MAX} onChange={(event) => setName(event.target.value)} />}</Field>
        <Reasons value={why} onChange={setWhy} />
        <Field label="Reason for the staff" hint="Kept with your name. Players and server owners do not see it.">
          {(props) => <Textarea {...props} value={reason} maxLength={REASON_MAX} onChange={(event) => setReason(event.target.value)} />}
        </Field>
        <Button type="submit" variant="danger-solid" className="self-start" disabled={!complete} loading={block.isPending}>
          Block on every server
        </Button>
      </form>
    </Card>
  );
}
