// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { toast } from 'sonner';
import { toastError } from '@/lib/feedback';
import { PICTURE_TYPES, pictureProblem } from '@/lib/pictures';
import { Avatar } from '@/ui/avatar';
import { Button } from '@/ui/button';
import { Row } from '@/ui/group';
import { sessionKeys, type User } from '@/features/session';
import { removeAvatar, uploadAvatar } from '../api';

/** Your profile picture: upload, change or remove it (once your email is confirmed). */
export function Picture({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const input = useRef<HTMLInputElement>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const saved = (updated: User, message: string) => {
    queryClient.setQueryData(sessionKeys.me, updated);
    toast.success(message);
  };
  const change = useMutation({
    mutationFn: (file: File) => uploadAvatar(file, setProgress),
    onSuccess: (updated) => saved(updated, 'Profile picture saved.'),
    onError: (error) => toastError(error, 'The picture could not be saved.'),
    onSettled: () => setProgress(null),
  });
  const remove = useMutation({
    mutationFn: removeAvatar,
    onSuccess: (updated) => saved(updated, 'Profile picture removed.'),
  });
  const choose = (file: File | undefined) => {
    if (!file) return;
    const problem = pictureProblem(file);
    if (problem) return toast.error(problem);
    change.mutate(file);
  };
  const confirmed = !!user.email_verified_at;
  return (
    <Row
      label="Picture"
      hint={
        confirmed
          ? 'PNG, JPEG, WebP or GIF, up to 4 MB. It is cropped to a square and shown to everyone.'
          : 'Confirm your email to add a profile picture.'
      }
    >
      <div className="flex items-center gap-3">
        <Avatar name={user.nickname} url={user.avatar_url} className="size-12 text-lead" />
        <input
          ref={input}
          type="file"
          accept={PICTURE_TYPES.join(',')}
          className="hidden"
          onChange={(e) => {
            choose(e.target.files?.[0]);
            e.target.value = '';
          }}
        />
        <Button
          variant="secondary"
          disabled={!confirmed || remove.isPending}
          loading={change.isPending}
          onClick={() => input.current?.click()}
        >
          {change.isPending && progress !== null && progress < 1
            ? `Uploading ${Math.round(progress * 100)}%`
            : user.avatar_url
              ? 'Change picture'
              : 'Add picture'}
        </Button>
        {user.avatar_url && (
          <Button variant="ghost" loading={remove.isPending} disabled={change.isPending} onClick={() => remove.mutate()}>
            Remove
          </Button>
        )}
      </div>
    </Row>
  );
}
