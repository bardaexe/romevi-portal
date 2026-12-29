// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Dialog } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { Skeleton } from '@/ui/skeleton';
import { useAnswer, useOrder } from '../api';
import { usePanel } from '../context';
import type { Secret } from '../types';
import { ConfirmIdentity } from './confirm-identity';
import { Failed } from './gate';

/** The table of the resources' own secrets: the only one that takes new names. */
const VARIABLES = 'variables';
const SECRET_MAX = 4096;

/** secrets.toml: which secrets are set, and a new value for one. The values themselves never come here. */
export function Secrets() {
  const { id } = usePanel();
  const answer = useAnswer<{ secrets: Secret[] }>(id, 'secrets.list');
  const [open, setOpen] = useState<{ table: string; key: string | null } | null>(null);
  return (
    <>
      <div className="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
        <div>
          <h2 className="text-lead font-semibold">Passwords and keys</h2>
          <p className="mt-0.5 text-secondary text-fg-3">They stay in secrets.toml on the server. You can replace one, never read it.</p>
        </div>
        <Button size="sm" onClick={() => setOpen({ table: VARIABLES, key: null })}>
          Add
        </Button>
      </div>
      {answer.isPending && <Skeleton className="m-5 h-24" />}
      {answer.isError && (
        <div className="p-5">
          <Failed error={answer.error} />
        </div>
      )}
      <ul className="divide-y divide-line">
        {answer.data?.secrets.map((secret) => (
          <li key={`${secret.table}.${secret.key}`} className="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3">
            <div className="min-w-0 flex-1 basis-40">
              <p className="truncate font-mono text-secondary">{secret.key}</p>
              <p className="mt-0.5 text-caption text-fg-3">{secret.locked ? 'Changed on the server’s machine only' : secret.table === VARIABLES ? 'For your resources' : `[${secret.table}]`}</p>
            </div>
            <Badge tone={secret.set ? 'ok' : 'neutral'}>{secret.set ? 'Set' : 'Empty'}</Badge>
            {!secret.locked && (
              <Button size="sm" onClick={() => setOpen(secret)}>
                {secret.set ? 'Replace' : 'Set'}
              </Button>
            )}
          </li>
        ))}
      </ul>
      {open && <SecretDialog table={open.table} known={open.key} onClose={() => setOpen(null)} />}
    </>
  );
}

function SecretDialog({ table, known, onClose }: { table: string; known: string | null; onClose: () => void }) {
  const { id } = usePanel();
  const [key, setKey] = useState(known ?? '');
  const [value, setValue] = useState('');
  const save = useOrder(id, 'secrets.set', { done: 'Saved. It counts from the next restart.', changes: ['secrets.list'] });
  return (
    <Dialog
      open
      onOpenChange={onClose}
      title={known ? `A new value for ${known}` : 'A new password'}
      description="It goes to your server and is kept only there."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" type="submit" form="secret" disabled={!key.trim() || !value} loading={save.isPending}>
            Save
          </Button>
        </>
      }
    >
      <form
        id="secret"
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate({ table, key: key.trim(), value }, { onSuccess: onClose });
        }}
      >
        {!known && <Field label="Name" hint="The one the resource’s guide gives.">{(props) => <Input {...props} value={key} autoComplete="off" onChange={(e) => setKey(e.target.value)} />}</Field>}
        <Field label="Value">{(props) => <Input {...props} type="password" autoComplete="new-password" maxLength={SECRET_MAX} value={value} onChange={(e) => setValue(e.target.value)} />}</Field>
      </form>
      <ConfirmIdentity />
    </Dialog>
  );
}
