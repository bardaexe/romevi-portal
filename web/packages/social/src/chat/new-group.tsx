// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { Avatar } from '../ui/avatar';
import { Button } from '../ui/button';
import { Dialog } from '../ui/dialog';
import { Field, Input } from '../ui/input';
import { Spinner } from '../ui/spinner';
import { Checkbox } from '../ui/checkbox';
import type { Person } from '../api';
import { toastFailure } from '../errors';
import { useSocial } from '../host';
import { useFriends } from '../queries';
import { useText } from '../text';
import { useChat } from './context';

/** Friends one new group can start with. */
const MAX_PICKED = 24;
/** The most characters in a group's name. */
export const GROUP_NAME_MAX = 48;

/** Friends to pick from, searchable. */
export function FriendPicker({ picked, onToggle, exclude = [], single }: { picked: string[]; onToggle: (person: Person) => void; exclude?: string[]; single?: boolean }) {
  const text = useText();
  const friends = useFriends();
  const [query, setQuery] = useState('');
  const list = (friends.data?.friends ?? []).filter((friend) => !exclude.includes(friend.id) && (!query || friend.nickname.toLowerCase().includes(query.toLowerCase()) || friend.username.includes(query.toLowerCase().replace(/^@/, ''))));
  return (
    <div className="flex flex-col gap-2">
      <Input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={text('friends.search')} aria-label={text('friends.search')} />
      <ul className="-mx-2 max-h-72 overflow-y-auto">
        {friends.isPending && (
          <li className="grid h-16 place-items-center text-accent">
            <Spinner className="size-4" />
          </li>
        )}
        {!friends.isPending && list.length === 0 && <li className="px-2 py-3 text-secondary text-fg-3">{query ? text('groups.noMatch') : text('groups.noFriends')}</li>}
        {list.map((friend) => (
          <li key={friend.id}>
            <button type="button" className="flex w-full cursor-pointer items-center gap-3 rounded-md px-2 py-1.5 text-start hover:bg-fill-2" onClick={() => onToggle(friend)}>
              <Avatar name={friend.nickname} url={friend.avatar_url} />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-body font-medium text-fg">{friend.nickname}</span>
                <span className="block truncate text-caption text-fg-3"><bdi>@{friend.username}</bdi></span>
              </span>
              {!single && <Checkbox checked={picked.includes(friend.id)} onCheckedChange={() => onToggle(friend)} label={text('groups.addPerson', { name: friend.nickname })} />}
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** Starts a group with friends picked from the list. */
export function NewGroup({ open, onClose }: { open: boolean; onClose: () => void }) {
  const text = useText();
  const { api } = useSocial();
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
    mutationFn: () => api.createGroup(name.trim(), picked),
    onSuccess: (group) => {
      onClose();
      chat.reload();
      chat.show(group.id);
    },
    onError: toastFailure(text),
  });
  return (
    <Dialog
      open={open}
      onOpenChange={(isOpen) => !isOpen && onClose()}
      title={text('friends.newGroup')}
      description={text('groups.newText')}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {text('actions.cancel')}
          </Button>
          <Button variant="primary" loading={create.isPending} disabled={!name.trim() || picked.length === 0} onClick={() => create.mutate()}>
            {picked.length ? text('groups.createCount', { count: picked.length + 1 }) : text('groups.create')}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <Field label={text('groups.name')}>{(props) => <Input {...props} value={name} onChange={(e) => setName(e.target.value)} maxLength={GROUP_NAME_MAX} placeholder={text('groups.namePlaceholder')} autoFocus />}</Field>
        <FriendPicker picked={picked} onToggle={(person) => setPicked((previous) => (previous.includes(person.id) ? previous.filter((id) => id !== person.id) : previous.length < MAX_PICKED ? [...previous, person.id] : previous))} />
      </div>
    </Dialog>
  );
}
