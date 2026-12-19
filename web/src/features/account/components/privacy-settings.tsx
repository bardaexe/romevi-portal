// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { toastError } from '@/lib/feedback';
import { Group, Row } from '@/ui/group';
import { profileKeys } from '@/features/profiles';
import { sessionKeys, usesAssets, type Audience, type Privacy, type User } from '@/features/session';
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
    onSuccess: (updated) => {
      queryClient.setQueryData(sessionKeys.me, updated);
      void queryClient.invalidateQueries({ queryKey: profileKeys.all });
      toast.success('Privacy saved.');
    },
    onError: (error) => toastError(error, 'That did not work. Try again.'),
  });
  const privacy = save.isPending && save.variables ? save.variables : user.privacy;
  const set = (change: Partial<Privacy>) => save.mutate({ ...user.privacy, ...change });
  const choose = (value: string, options: [string, string][], onChange: (next: string) => void, label: string) => (
    <select
      aria-label={label}
      value={value}
      disabled={save.isPending}
      onChange={(e) => onChange(e.target.value)}
      className="h-9 w-44 cursor-pointer rounded-md pointer-coarse:h-11 border border-line bg-fill-1 px-3 text-body text-fg hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none disabled:opacity-60"
    >
      {options.map(([optionValue, optionLabel]) => (
        <option key={optionValue} value={optionValue}>
          {optionLabel}
        </option>
      ))}
    </select>
  );
  return (
    <Group title="Privacy" description="Your nickname and picture show wherever you do. People you block see none of this and can't reach you.">
      <Row label="About you" hint="What you wrote about yourself.">
        {choose(privacy.show_about, AUDIENCES, (value) => set({ show_about: value as Audience }), 'Who sees your about text')}
      </Row>
      <Row label="Servers" hint="The listed servers you run.">
        {choose(privacy.show_servers, AUDIENCES, (value) => set({ show_servers: value as Audience }), 'Who sees your servers')}
      </Row>
      {usesAssets(user) && (
        <Row label="Assets" hint="The names of the assets you made. Their files are never shown.">
          {choose(privacy.show_assets, AUDIENCES, (value) => set({ show_assets: value as Audience }), 'Who sees your assets')}
        </Row>
      )}
      <Row label="Friend requests" hint="Who can ask to be your friend.">
        {choose(
          privacy.friend_requests,
          [
            ['everyone', 'Everyone'],
            ['nobody', 'No one'],
          ],
          (value) => set({ friend_requests: value as Privacy['friend_requests'] }),
          'Who can send you friend requests',
        )}
      </Row>
      <Row label="Messages" hint="Who can message you and add you to groups.">
        {choose(
          privacy.messages,
          [
            ['friends', 'Friends'],
            ['nobody', 'No one'],
          ],
          (value) => set({ messages: value as Privacy['messages'] }),
          'Who can message you',
        )}
      </Row>
    </Group>
  );
}
