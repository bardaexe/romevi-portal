// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { LogOut, Pencil, Trash2, UserMinus, UserPlus } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Avatar } from '@/ui/avatar';
import { Button } from '@/ui/button';
import { Confirm, Dialog } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { toastFailure as failed } from '@/lib/feedback';
import { UserName } from '@/features/profiles';
import { addMembers, chatKeys, deleteGroup, removeMember, renameGroup, type ConversationView } from '../api';
import { useChat } from '../context';
import { FriendPicker } from './new-group';

/** A group's name and people: the owner renames it, adds and removes people, or deletes it; others leave. */
export function GroupSettings({ view, open, onClose }: { view: ConversationView; open: boolean; onClose: () => void }) {
  const chat = useChat();
  const queryClient = useQueryClient();
  const owner = view.owner_id === chat.me;
  const [name, setName] = useState(view.name ?? '');
  const [adding, setAdding] = useState<string[] | null>(null);
  const [confirm, setConfirm] = useState<'leave' | 'delete' | null>(null);
  useEffect(() => setName(view.name ?? ''), [view.name]);
  const fresh = (v?: ConversationView) => {
    if (v) queryClient.setQueryData(chatKeys.conversation(view.id), v);
    else void queryClient.invalidateQueries({ queryKey: chatKeys.conversation(view.id) });
    chat.reload();
  };
  const rename = useMutation({
    mutationFn: () => renameGroup(view.id, name.trim()),
    onSuccess: (v) => {
      fresh(v);
      toast.success('Renamed.');
    },
    onError: failed,
  });
  const add = useMutation({
    mutationFn: (members: string[]) => addMembers(view.id, members),
    onSuccess: (v) => {
      fresh(v);
      setAdding(null);
    },
    onError: failed,
  });
  const remove = useMutation({
    mutationFn: (user: string) => removeMember(view.id, user),
    onSuccess: (_, user) => {
      if (user === chat.me) {
        onClose();
        chat.reload();
        chat.show(null);
      } else fresh();
    },
    onError: failed,
  });
  const destroy = useMutation({
    mutationFn: () => deleteGroup(view.id),
    onSuccess: () => {
      onClose();
      chat.reload();
      chat.show(null);
    },
    onError: failed,
  });

  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()} title={view.name ?? 'Group'} description={owner ? 'You own this group.' : 'Only the owner can rename it or change who is in it.'}>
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
              <Field label="Name">{(p) => <Input {...p} value={name} onChange={(e) => setName(e.target.value)} maxLength={48} />}</Field>
            </div>
            <Button type="submit" loading={rename.isPending} disabled={!name.trim() || name.trim() === view.name}>
              <Pencil /> Rename
            </Button>
          </form>
        )}

        <div>
          <div className="flex items-center justify-between pb-1.5">
            <h3 className="text-secondary font-semibold text-fg-2">
              {view.members.length} {view.members.length === 1 ? 'person' : 'people'}
            </h3>
            {owner && adding === null && (
              <Button size="sm" variant="ghost" onClick={() => setAdding([])}>
                <UserPlus /> Add friends
              </Button>
            )}
          </div>
          {adding !== null ? (
            <div className="flex flex-col gap-3">
              <FriendPicker picked={adding} exclude={view.members.map((m) => m.id)} onToggle={(p) => setAdding((l) => (l!.includes(p.id) ? l!.filter((x) => x !== p.id) : [...l!, p.id]))} />
              <div className="flex justify-end gap-2">
                <Button variant="ghost" onClick={() => setAdding(null)}>
                  Cancel
                </Button>
                <Button variant="primary" disabled={!adding.length} loading={add.isPending} onClick={() => add.mutate(adding)}>
                  Add {adding.length || ''}
                </Button>
              </div>
            </div>
          ) : (
            <ul className="-mx-2">
              {view.members.map((m) => (
                <li key={m.id} className="flex items-center gap-3 rounded-md px-2 py-1.5 hover:bg-fill-1">
                  <Avatar name={m.nickname} url={m.avatar_url} />
                  <span className="min-w-0 flex-1">
                    <UserName user={m.id} className="block truncate text-body font-medium text-fg">
                      {m.nickname}
                    </UserName>
                    <span className="block truncate text-caption text-fg-3">{m.id === view.owner_id ? 'Owner' : `@${m.username}`}</span>
                  </span>
                  {owner && m.id !== chat.me && (
                    <Button size="icon-sm" variant="ghost" aria-label={`Remove ${m.nickname}`} loading={remove.isPending && remove.variables === m.id} onClick={() => remove.mutate(m.id)}>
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
            <LogOut /> Leave group
          </Button>
          {owner && (
            <Button variant="danger" onClick={() => setConfirm('delete')}>
              <Trash2 /> Delete group
            </Button>
          )}
        </div>
      </div>
      <Confirm
        open={confirm === 'leave'}
        onOpenChange={(o) => !o && setConfirm(null)}
        title="Leave this group?"
        description={owner ? 'Whoever joined first after you becomes its owner. If you are the last one, the group is deleted.' : 'You stop seeing its messages. Its owner can add you back.'}
        confirmLabel="Leave group"
        loading={remove.isPending}
        onConfirm={() => chat.me && remove.mutate(chat.me)}
      />
      <Confirm
        open={confirm === 'delete'}
        onOpenChange={(o) => !o && setConfirm(null)}
        title="Delete this group?"
        description="Its messages are deleted for everyone. This cannot be undone."
        confirmLabel="Delete group"
        loading={destroy.isPending}
        onConfirm={() => destroy.mutate()}
      />
    </Dialog>
  );
}
