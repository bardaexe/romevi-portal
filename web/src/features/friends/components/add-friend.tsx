// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { UserPlus } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { toast } from 'sonner';
import { Spinner } from '@/ui/spinner';
import { ApiError } from '@/lib/api';
import { classNames } from '@/lib/class-names';
import { sentence } from '@/lib/feedback';
import { friendKeys, requestFriend } from '../api';
import { iconButton } from './rows';

/** Sends a friend request by username. What was typed stays while the form is closed. */
export function AddFriend({ open, onClose }: { open: boolean; onClose: () => void }) {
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
    mutationFn: requestFriend,
    onSuccess: (result, name) => {
      toast.success(result.status === 'friends' ? `You and @${name.replace(/^@/, '')} are friends now.` : `Friend request sent to @${name.replace(/^@/, '')}.`);
      setUsername('');
      onClose();
      void queryClient.invalidateQueries({ queryKey: friendKeys.friends });
    },
    onError: (error) => setAddError(error instanceof ApiError ? sentence(error.message) : 'That did not work. Try again.'),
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
        <div className="flex items-center gap-1 rounded-md border border-line bg-fill-1 py-0.5 pr-0.5 pl-2.5 focus-within:border-accent/60 focus-within:ring-2 focus-within:ring-accent/25">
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
            placeholder="username"
            aria-label="Username to add"
            aria-invalid={addError ? true : undefined}
            maxLength={21}
            autoComplete="off"
            spellCheck={false}
            className="h-8 min-w-0 flex-1 bg-transparent text-body text-fg placeholder:text-fg-4 focus:outline-none"
          />
          <button type="submit" className={classNames(iconButton, 'text-accent-fg')} disabled={!username.trim() || add.isPending} aria-label="Send friend request">
            {add.isPending ? <Spinner className="size-3.5" /> : <UserPlus />}
          </button>
        </div>
        <p className={classNames('pt-1.5 pl-0.5 text-caption', addError ? 'text-bad' : 'text-fg-4')}>{addError ?? 'Their username, as on their profile.'}</p>
      </form>
  );
}
