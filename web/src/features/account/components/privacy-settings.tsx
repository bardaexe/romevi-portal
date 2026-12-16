// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { toastError } from '@/lib/feedback';
import { Group, Row } from '@/ui/group';
import { profileKeys } from '@/features/profiles';
import { sessionKeys, type Audience, type Privacy, type User } from '@/features/session';
import { savePrivacy } from '../api';

const AUDIENCES: [Audience, string][] = [
  ['everyone', 'Everyone'],
  ['friends', 'Friends only'],
  ['nobody', 'Only me'],
];


/** Who sees what on your profile, and who may reach you. Each choice is saved as it is made. */
export function PrivacySettings({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const save = useMutation({
    mutationFn: savePrivacy,
    onSuccess: (u) => {
      queryClient.setQueryData(sessionKeys.me, u);
      void queryClient.invalidateQueries({ queryKey: profileKeys.all });
      toast.success('Privacy saved.');
    },
    onError: (e) => toastError(e, 'That did not work. Try again.'),
  });
  const p = save.isPending && save.variables ? save.variables : user.privacy;
  const set = (change: Partial<Privacy>) => save.mutate({ ...user.privacy, ...change });
  const choose = (value: string, options: [string, string][], onChange: (v: string) => void, label: string) => (
    <select
      aria-label={label}
      value={value}
      disabled={save.isPending}
      onChange={(e) => onChange(e.target.value)}
      className="h-9 w-44 cursor-pointer rounded-md pointer-coarse:h-11 border border-line bg-fill-1 px-3 text-body text-fg hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none disabled:opacity-60"
    >
      {options.map(([v, l]) => (
        <option key={v} value={v}>
          {l}
        </option>
      ))}
    </select>
  );
  return (
    <Group title="Privacy" description="Your nickname and picture show wherever you do. People you block see none of this and can't reach you.">
      <Row label="About you" hint="What you wrote about yourself.">
        {choose(p.show_about, AUDIENCES, (v) => set({ show_about: v as Audience }), 'Who sees your about text')}
      </Row>
      <Row label="Servers" hint="The listed servers you run.">
        {choose(p.show_servers, AUDIENCES, (v) => set({ show_servers: v as Audience }), 'Who sees your servers')}
      </Row>
      <Row label="Assets" hint="The names of the assets you made. Their files are never shown.">
        {choose(p.show_assets, AUDIENCES, (v) => set({ show_assets: v as Audience }), 'Who sees your assets')}
      </Row>
      <Row label="Friend requests" hint="Who can ask to be your friend.">
        {choose(
          p.friend_requests,
          [
            ['everyone', 'Everyone'],
            ['nobody', 'No one'],
          ],
          (v) => set({ friend_requests: v as Privacy['friend_requests'] }),
          'Who can send you friend requests',
        )}
      </Row>
      <Row label="Messages" hint="Who can message you and add you to groups.">
        {choose(
          p.messages,
          [
            ['friends', 'Friends'],
            ['nobody', 'No one'],
          ],
          (v) => set({ messages: v as Privacy['messages'] }),
          'Who can message you',
        )}
      </Row>
    </Group>
  );
}
