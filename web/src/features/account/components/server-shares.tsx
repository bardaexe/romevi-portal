// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { toast } from 'sonner';
import { toastError } from '@/lib/feedback';
import { ago } from '@/lib/format';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Confirm } from '@/ui/dialog';
import { Group, Row } from '@/ui/group';
import { Switch } from '@/ui/switch';
import type { User } from '@/features/session';
import { accountKeys, letAskAgain, setProfileShare, useProfileShares, type ProfileField, type ProfileShares } from '../api';
import { PROFILE_FIELDS, shareSummary } from '../sharing';

/** One field switched on or off for one server. */
interface ShareChange {
  server: ProfileShares;
  field: ProfileField;
  on: boolean;
}

/**
 * Game servers that asked for your profile in the game: a switch per field, and an undo for
 * "Don't ask again". Each switch is saved as it is flipped; sharing your email asks first.
 */
export function ServerShares({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const shares = useProfileShares();
  const [email, setEmail] = useState<ShareChange | null>(null);
  const set = useMutation({
    mutationFn: ({ server, field, on }: ShareChange) => setProfileShare(server.server_id, field, on ? 'shared' : 'refused'),
    onSuccess: (saved) => {
      queryClient.setQueryData<ProfileShares[]>(accountKeys.profileShares, (list) => list?.map((share) => (share.server_id === saved.server_id ? saved : share)));
      setEmail(null);
    },
    onError: (error) => toastError(error, 'That did not work. Try again.'),
  });
  const askAgain = useMutation({
    mutationFn: (server: ProfileShares) => letAskAgain(server.server_id),
    onSuccess: (_, server) => {
      void queryClient.invalidateQueries({ queryKey: accountKeys.profileShares });
      toast.success(`${server.name} may ask again the next time you play there.`);
    },
    onError: (error) => toastError(error, 'That did not work. Try again.'),
  });
  const flip = (change: ShareChange) => (change.field === 'email' && change.on ? setEmail(change) : set.mutate(change));
  const confirmed = !!user.email_verified_at;
  const list = shares.data;
  return (
    <Group
      title="Servers you share with"
      description="Every server you join gets your picture, username and nickname. Your email address and about text go only to servers you allow. A field switched on is sent to that server whenever its scripts ask; switching it off stops that. Data a server already received can't be taken back: ask its owner to delete it."
    >
      {list?.length === 0 && <Row label="None yet" hint="When a server asks for your email address or about text, your answer shows here." />}
      {list?.map((server) => {
        const never = PROFILE_FIELDS.some(([field]) => server.fields[field] === 'never');
        return (
          <Row
            key={server.server_id}
            stacked
            label={server.name}
            hint={
              <>
                {shareSummary(server.fields)} <span className="tabular-nums">Changed {ago(server.updated_at)}.</span>
              </>
            }
          >
            <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
              {PROFILE_FIELDS.map(([field, label]) => {
                const pending = set.isPending && set.variables.server.server_id === server.server_id && set.variables.field === field;
                const on = pending ? set.variables.on : server.fields[field] === 'shared';
                // An unconfirmed email is never sent, so it can't be switched on; it can be switched off.
                const locked = field === 'email' && !confirmed && !on;
                return (
                  <span key={field} className="flex items-center gap-2 text-body text-fg-2">
                    <Switch
                      checked={on}
                      disabled={pending || locked}
                      label={`Share your ${label.toLowerCase()} with ${server.name}`}
                      onCheckedChange={(checked) => flip({ server, field, on: checked })}
                    />
                    {label}
                    {server.fields[field] === 'never' && <Badge>Won't ask</Badge>}
                  </span>
                );
              })}
            </div>
            {(never || !confirmed) && (
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span className="text-secondary text-fg-3">
                  {!confirmed && 'Your email is shared only once it is confirmed. '}
                  {never && 'You chose "Don\'t ask again" for some fields.'}
                </span>
                {never && (
                  <Button size="sm" variant="ghost" loading={askAgain.isPending && askAgain.variables.server_id === server.server_id} onClick={() => askAgain.mutate(server)}>
                    Let it ask again
                  </Button>
                )}
              </div>
            )}
          </Row>
        );
      })}
      <Confirm
        open={!!email}
        onOpenChange={(open) => !open && setEmail(null)}
        title={`Share your email with ${email?.server.name ?? 'this server'}?`}
        description={`Its owner gets ${user.email ?? 'your email address'} and may contact you or keep it. Switching it off later stops new answers, but can't take back what the server already received.`}
        confirmLabel="Share email"
        destructive={false}
        loading={set.isPending}
        onConfirm={() => email && set.mutate(email)}
      />
    </Group>
  );
}
