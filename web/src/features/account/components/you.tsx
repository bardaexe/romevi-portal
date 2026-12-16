// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Link } from 'react-router';
import { toast } from 'sonner';
import { toastError } from '@/lib/feedback';
import { date } from '@/lib/format';
import { Button } from '@/ui/button';
import { Group, Row } from '@/ui/group';
import { Input, Textarea } from '@/ui/input';
import { profileKeys } from '@/features/profiles';
import { sessionKeys, type User } from '@/features/session';
import { saveProfile } from '../api';
import { Picture } from './picture';

/** What everyone sees of you: picture, username, nickname and a few lines about you. */
export function YouGroup({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [nickname, setNickname] = useState(user.nickname);
  const save = useMutation({
    mutationFn: () => saveProfile({ nickname }),
    onSuccess: (updated) => {
      queryClient.setQueryData(sessionKeys.me, updated);
      toast.success('Nickname saved.');
    },
  });
  return (
    <Group title="You">
      <Picture user={user} />
      <Row label="Username" hint={`Member since ${date(user.created_at)}. Usernames can't be changed.`}>
        <span className="font-mono text-body text-fg-2">@{user.username}</span>
      </Row>
      <Row label="Nickname" hint="The name people see in the portal and the server list.">
        <form
          className="flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            save.mutate();
          }}
        >
          <Input aria-label="Nickname" className="w-48" value={nickname} maxLength={32} onChange={(e) => setNickname(e.target.value)} />
          <Button type="submit" loading={save.isPending} disabled={!nickname.trim() || nickname === user.nickname}>
            Save
          </Button>
        </form>
      </Row>
      <About user={user} />
    </Group>
  );
}

/** The few lines on your profile, saved with their own button. */
function About({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [about, setAbout] = useState(user.about);
  const save = useMutation({
    mutationFn: () => saveProfile({ about }),
    onSuccess: (updated) => {
      queryClient.setQueryData(sessionKeys.me, updated);
      void queryClient.invalidateQueries({ queryKey: profileKeys.all });
      toast.success('Saved.');
    },
    onError: (error) => toastError(error, 'That did not work. Try again.'),
  });
  return (
    <Row
      stacked
      label="About you"
      hint={
        <>
          A few lines on <Link to={`/u/${user.username}`} className="text-accent-fg hover:underline">your profile</Link>. Who sees them is under Privacy.
        </>
      }
    >
      <form
        className="flex w-full max-w-[680px] flex-col items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate();
        }}
      >
        <Textarea aria-label="About you" rows={4} value={about} maxLength={1000} onChange={(e) => setAbout(e.target.value)} placeholder="What you play, where to find you, anything you like." className="w-full" />
        <div className="flex items-center gap-3">
          <span className="tabular-nums text-caption text-fg-4">{about.length} / 1000</span>
          <Button type="submit" loading={save.isPending} disabled={about === user.about}>
            Save
          </Button>
        </div>
      </form>
    </Row>
  );
}
