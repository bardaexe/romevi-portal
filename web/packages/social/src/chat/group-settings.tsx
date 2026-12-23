// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LogOut, Pencil, Trash2, UserMinus, UserPlus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Avatar } from '../ui/avatar';
import { Button } from '../ui/button';
import { Confirm, Dialog } from '../ui/dialog';
import { Field, Input } from '../ui/input';
import type { ConversationView } from '../api';
import { toastFailure } from '../errors';
import { useSocial } from '../host';
import { UserName } from '../people/user-name';
import { socialKeys } from '../queries';
import { useText } from '../text';
import { useChat } from './context';
import { FriendPicker, GROUP_NAME_MAX } from './new-group';

/** A group's name and people: the owner renames it, adds and removes people, or deletes it; others leave. */
export function GroupSettings({ view, open, onClose }: { view: ConversationView; open: boolean; onClose: () => void }) {
  const text = useText();
  const { api } = useSocial();
  const chat = useChat();
  const queryClient = useQueryClient();
  const owner = view.owner_id === chat.me;
  const [name, setName] = useState(view.name ?? '');
  const [adding, setAdding] = useState<string[] | null>(null);
  const [confirm, setConfirm] = useState<'leave' | 'delete' | null>(null);
  useEffect(() => setName(view.name ?? ''), [view.name]);
  const fresh = (updated?: ConversationView) => {
    if (updated) queryClient.setQueryData(socialKeys.conversation(view.id), updated);
    else void queryClient.invalidateQueries({ queryKey: socialKeys.conversation(view.id) });
    chat.reload();
  };
  const rename = useMutation({
    mutationFn: () => api.renameGroup(view.id, name.trim()),
    onSuccess: (updated) => {
      fresh(updated);
      toast.success(text('groups.renamed'));
    },
    onError: toastFailure(text),
  });
  const add = useMutation({
    mutationFn: (members: string[]) => api.addMembers(view.id, members),
    onSuccess: (updated) => {
      fresh(updated);
      setAdding(null);
    },
    onError: toastFailure(text),
  });
  const remove = useMutation({
    mutationFn: (user: string) => api.removeMember(view.id, user),
    onSuccess: (_, user) => {
      if (user === chat.me) {
        onClose();
        chat.reload();
        chat.show(null);
      } else fresh();
    },
    onError: toastFailure(text),
  });
  const destroy = useMutation({
    mutationFn: () => api.deleteGroup(view.id),
    onSuccess: () => {
      onClose();
      chat.reload();
      chat.show(null);
    },
    onError: toastFailure(text),
  });

  return (
    <Dialog open={open} onOpenChange={(isOpen) => !isOpen && onClose()} title={view.name ?? text('chat.group')} description={owner ? text('groups.owned') : text('groups.notOwned')}>
      <div className="flex flex-col gap-5 pb-4">
        {owner && (
          <form
            className="flex items-end gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              if (name.trim() && name.trim() !== view.name) rename.mutate();
            }}
          >
            <div className="min-w-0 flex-1">
              <Field label={text('groups.name')}>{(props) => <Input {...props} value={name} onChange={(e) => setName(e.target.value)} maxLength={GROUP_NAME_MAX} />}</Field>
            </div>
            <Button type="submit" loading={rename.isPending} disabled={!name.trim() || name.trim() === view.name}>
              <Pencil /> {text('groups.rename')}
            </Button>
          </form>
        )}

        <div>
          <div className="flex items-center justify-between pb-1.5">
            <h3 className="text-secondary font-semibold text-fg-2">{text('chat.people', { count: view.members.length })}</h3>
            {owner && adding === null && (
              <Button size="sm" variant="ghost" onClick={() => setAdding([])}>
                <UserPlus /> {text('groups.addFriends')}
              </Button>
            )}
          </div>
          {adding !== null ? (
            <div className="flex flex-col gap-3">
              <FriendPicker picked={adding} exclude={view.members.map((member) => member.id)} onToggle={(person) => setAdding((previous) => (previous!.includes(person.id) ? previous!.filter((id) => id !== person.id) : [...previous!, person.id]))} />
              <div className="flex justify-end gap-2">
                <Button variant="ghost" onClick={() => setAdding(null)}>
                  {text('actions.cancel')}
                </Button>
                <Button variant="primary" disabled={!adding.length} loading={add.isPending} onClick={() => add.mutate(adding)}>
                  {adding.length ? text('groups.addCount', { count: adding.length }) : text('groups.addNone')}
                </Button>
              </div>
            </div>
          ) : (
            <ul className="-mx-2">
              {view.members.map((member) => (
                <li key={member.id} className="flex items-center gap-3 rounded-md px-2 py-1.5 hover:bg-fill-1">
                  <Avatar name={member.nickname} url={member.avatar_url} />
                  <span className="min-w-0 flex-1">
                    <UserName user={member.id} className="block truncate text-body font-medium text-fg">
                      {member.nickname}
                    </UserName>
                    <span className="block truncate text-caption text-fg-3">{member.id === view.owner_id ? text('groups.owner') : <bdi>@{member.username}</bdi>}</span>
                  </span>
                  {owner && member.id !== chat.me && (
                    <Button size="icon-sm" variant="ghost" aria-label={text('groups.remove', { name: member.nickname })} loading={remove.isPending && remove.variables === member.id} onClick={() => remove.mutate(member.id)}>
                      <UserMinus />
                    </Button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="flex flex-wrap justify-end gap-2 border-t border-line pt-4">
          <Button variant="ghost" onClick={() => setConfirm('leave')}>
            <LogOut className="rtl:-scale-x-100" /> {text('groups.leave')}
          </Button>
          {owner && (
            <Button variant="danger" onClick={() => setConfirm('delete')}>
              <Trash2 /> {text('groups.delete')}
            </Button>
          )}
        </div>
      </div>
      <Confirm
        open={confirm === 'leave'}
        onOpenChange={(isOpen) => !isOpen && setConfirm(null)}
        title={text('groups.leaveTitle')}
        description={owner ? text('groups.leaveOwner') : text('groups.leaveMember')}
        confirmLabel={text('groups.leave')}
        loading={remove.isPending}
        onConfirm={() => chat.me && remove.mutate(chat.me)}
      />
      <Confirm
        open={confirm === 'delete'}
        onOpenChange={(isOpen) => !isOpen && setConfirm(null)}
        title={text('groups.deleteTitle')}
        description={text('groups.deleteText')}
        confirmLabel={text('groups.delete')}
        loading={destroy.isPending}
        onConfirm={() => destroy.mutate()}
      />
    </Dialog>
  );
}
