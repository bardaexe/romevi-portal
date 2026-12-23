// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { UserPlus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { Spinner } from '../ui/spinner';
import { classNames } from '../lib/class-names';
import { failureText } from '../errors';
import { useSocial } from '../host';
import { socialKeys } from '../queries';
import { useText } from '../text';
import { iconButton } from './rows';

/** The longest text the field takes: a username (20 characters) and its @. */
const FIELD_MAX = 21;

/** Sends a friend request by username. What was typed stays while the form is closed. */
export function AddFriend({ open, onClose }: { open: boolean; onClose: () => void }) {
  const text = useText();
  const { api } = useSocial();
  const queryClient = useQueryClient();
  const [username, setUsername] = useState('');
  const [addError, setAddError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!open) return;
    setAddError(null);
    requestAnimationFrame(() => input.current?.focus());
  }, [open]);
  const add = useMutation({
    mutationFn: (name: string) => api.requestFriend(name),
    onSuccess: (result, name) => {
      toast.success(text(result.status === 'friends' ? 'friends.friendsNow' : 'friends.requestSentTo', { name: `@${name.replace(/^@/, '')}` }));
      setUsername('');
      onClose();
      void queryClient.invalidateQueries({ queryKey: socialKeys.friends });
    },
    onError: (error) => setAddError(failureText(error, text)),
  });
  if (!open) return null;
  return (
      <form
        className="px-[14px] pt-3"
        onSubmit={(e) => {
          e.preventDefault();
          const name = username.trim();
          if (name) add.mutate(name);
        }}
      >
        <div className="flex items-center gap-1 rounded-md border border-line bg-fill-1 py-0.5 pe-0.5 ps-2.5 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
          <span className="text-body text-fg-4">@</span>
          <input
            ref={input}
            value={username}
            onChange={(e) => {
              setUsername(e.target.value);
              setAddError(null);
            }}
            onKeyDown={(e) => {
              if (e.key === 'Escape') onClose();
            }}
            placeholder={text('friends.username')}
            aria-label={text('friends.usernameLabel')}
            aria-invalid={addError ? true : undefined}
            maxLength={FIELD_MAX}
            autoComplete="off"
            spellCheck={false}
            className="h-8 min-w-0 flex-1 bg-transparent text-body text-fg placeholder:text-fg-4 focus:outline-none"
          />
          <button type="submit" className={classNames(iconButton, 'text-accent-fg')} disabled={!username.trim() || add.isPending} aria-label={text('friends.sendRequest')}>
            {add.isPending ? <Spinner className="size-3.5" /> : <UserPlus />}
          </button>
        </div>
        <p className={classNames('pt-1.5 ps-0.5 text-caption', addError ? 'text-bad' : 'text-fg-4')}>{addError ?? text('friends.usernameHint')}</p>
      </form>
  );
}
