// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { UserPlus, Users } from 'lucide-react';
import { useState } from 'react';
import { Avatar } from '@/ui/avatar';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Confirm, Dialog } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { Field, Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { Checkbox } from '@/ui/switch';
import { usePeople, useRemovePerson, useSavePerson } from '../api';
import { usePanel } from '../context';
import { RIGHT_TEXT } from '../rights';
import { RIGHTS, type Person, type Right } from '../types';
import { ConfirmIdentity } from './confirm-identity';
import { Failed } from './gate';

/** Who else may help, and with what. The owner's page only. */
export function PeoplePart() {
  const { id } = usePanel();
  const answer = usePeople(id);
  const [open, setOpen] = useState<Person | 'new' | null>(null);
  const [leaving, setLeaving] = useState<Person | null>(null);
  const remove = useRemovePerson(id);
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const add = (
    <Button variant="primary" onClick={() => setOpen('new')}>
      <UserPlus /> Add someone
    </Button>
  );
  return (
    <>
      {answer.data.length ? (
        <>
          <div className="mb-4 flex justify-end">{add}</div>
          <Card className="divide-y divide-line overflow-hidden">
            {answer.data.map((person) => (
              <div key={person.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3">
                <Avatar name={person.nickname} url={person.avatar_url} />
                <div className="min-w-0 flex-1 basis-52">
                  <p className="truncate font-medium">
                    {person.nickname} <span className="font-normal text-fg-3">{person.username}</span>
                  </p>
                  <div className="mt-1 flex flex-wrap gap-1">
                    {person.rights.map((right) => (
                      <Badge key={right}>{RIGHT_TEXT[right].name}</Badge>
                    ))}
                  </div>
                </div>
                <div className="flex gap-1">
                  <Button size="sm" onClick={() => setOpen(person)}>
                    Change
                  </Button>
                  <Button size="sm" variant="ghost" onClick={() => setLeaving(person)}>
                    Remove
                  </Button>
                </div>
              </div>
            ))}
          </Card>
        </>
      ) : (
        <Card>
          <Empty icon={Users} title="Only you so far" action={add}>
            Let someone help, with just what they need.
          </Empty>
        </Card>
      )}
      {open && <PersonDialog person={open === 'new' ? null : open} onClose={() => setOpen(null)} />}
      <Confirm
        open={!!leaving}
        onOpenChange={() => setLeaving(null)}
        title={`Remove ${leaving?.nickname}?`}
        description="They can no longer open this panel. A command they gave before stays done."
        confirmLabel="Remove"
        loading={remove.isPending}
        onConfirm={() => leaving && remove.mutate(leaving.id, { onSettled: () => setLeaving(null) })}
      >
        <ConfirmIdentity />
      </Confirm>
    </>
  );
}

function PersonDialog({ person, onClose }: { person: Person | null; onClose: () => void }) {
  const { id } = usePanel();
  const [username, setUsername] = useState(person?.username ?? '');
  const [rights, setRights] = useState<Right[]>(person?.rights ?? ['view']);
  const save = useSavePerson(id);
  const toggle = (right: Right, on: boolean) => setRights((held) => (on ? [...held, right] : held.filter((one) => one !== right)));
  return (
    <Dialog
      open
      onOpenChange={onClose}
      title={person ? `What ${person.nickname} may do` : 'Add someone'}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" type="submit" form="person" disabled={!username.trim()} loading={save.isPending}>
            {person ? 'Save' : 'Add'}
          </Button>
        </>
      }
    >
      <form
        id="person"
        className="flex flex-col gap-5"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate({ person: person?.id, username: username.trim(), rights }, { onSuccess: onClose });
        }}
      >
        {!person && <Field label="Username on the portal">{(props) => <Input {...props} value={username} autoComplete="off" autoCapitalize="off" onChange={(e) => setUsername(e.target.value)} />}</Field>}
        <fieldset className="flex flex-col gap-3">
          <legend className="sr-only">Rights</legend>
          {RIGHTS.filter((right) => right !== 'view').map((right) => {
            const { name, allows, trust } = RIGHT_TEXT[right];
            return (
              <div key={right} className="flex items-start gap-3">
                <span className="mt-px">
                  <Checkbox checked={rights.includes(right)} label={name} describedBy={`right-${right}`} onCheckedChange={(on) => toggle(right, on)} />
                </span>
                <button type="button" tabIndex={-1} aria-hidden className="min-w-0 cursor-pointer text-left" onClick={() => toggle(right, !rights.includes(right))}>
                  <span className="flex items-center gap-2 text-body">
                    {name} {trust && <Badge tone="warn">Full trust</Badge>}
                  </span>
                  <span id={`right-${right}`} className="block text-secondary text-fg-3">
                    {allows}
                  </span>
                </button>
              </div>
            );
          })}
        </fieldset>
        <p className="text-secondary text-fg-3">“Full trust” can do anything on your server, by a command, a script or a copy of its data.</p>
      </form>
      <ConfirmIdentity />
    </Dialog>
  );
}
