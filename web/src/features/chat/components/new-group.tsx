// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { Avatar } from '@/ui/avatar';
import { Button } from '@/ui/button';
import { Dialog } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { Spinner } from '@/ui/spinner';
import { Checkbox } from '@/ui/switch';
import { toastFailure as failed } from '@/lib/feedback';
import { useFriends, type Person } from '@/features/friends';
import { createGroup } from '../api';
import { useChat } from '../context';

/** Friends to pick from, searchable. */
export function FriendPicker({ picked, onToggle, exclude = [], single }: { picked: string[]; onToggle: (p: Person) => void; exclude?: string[]; single?: boolean }) {
  const friends = useFriends();
  const [q, setQ] = useState('');
  const list = (friends.data?.friends ?? []).filter((f) => !exclude.includes(f.id) && (!q || f.nickname.toLowerCase().includes(q.toLowerCase()) || f.username.includes(q.toLowerCase().replace(/^@/, ''))));
  return (
    <div className="flex flex-col gap-2">
      <Input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search friends" aria-label="Search friends" />
      <ul className="-mx-2 max-h-72 overflow-y-auto">
        {friends.isPending && (
          <li className="grid h-16 place-items-center text-accent">
            <Spinner className="size-4" />
          </li>
        )}
        {!friends.isPending && list.length === 0 && <li className="px-2 py-3 text-secondary text-fg-3">{q ? 'No friend matches.' : 'No friends to add.'}</li>}
        {list.map((f) => (
          <li key={f.id}>
            <button type="button" className="flex w-full cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-left hover:bg-fill-2" onClick={() => onToggle(f)}>
              <Avatar name={f.nickname} url={f.avatar_url} />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-body font-medium text-fg">{f.nickname}</span>
                <span className="block truncate text-caption text-fg-3">@{f.username}</span>
              </span>
              {!single && <Checkbox checked={picked.includes(f.id)} onCheckedChange={() => onToggle(f)} label={`Add ${f.nickname}`} />}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Starts a group with friends picked from the list. */
export function NewGroup({ open, onClose }: { open: boolean; onClose: () => void }) {
  const chat = useChat();
  const [name, setName] = useState('');
  const [picked, setPicked] = useState<string[]>([]);
  useEffect(() => {
    if (open) {
      setName('');
      setPicked([]);
    }
  }, [open]);
  const create = useMutation({
    mutationFn: () => createGroup(name.trim(), picked),
    onSuccess: (r) => {
      onClose();
      chat.reload();
      chat.show(r.id);
    },
    onError: failed,
  });
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title="New group"
      description="Up to 25 people. You can add more friends later."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="primary" loading={create.isPending} disabled={!name.trim() || picked.length === 0} onClick={() => create.mutate()}>
            Create group{picked.length ? ` (${picked.length + 1})` : ''}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <Field label="Name">{(p) => <Input {...p} value={name} onChange={(e) => setName(e.target.value)} maxLength={48} placeholder="Weekend crew" autoFocus />}</Field>
        <FriendPicker picked={picked} onToggle={(p) => setPicked((l) => (l.includes(p.id) ? l.filter((x) => x !== p.id) : l.length < 24 ? [...l, p.id] : l))} />
      </div>
    </Dialog>
  );
}
