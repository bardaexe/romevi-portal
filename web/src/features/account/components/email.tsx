// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { toast } from 'sonner';
import { ApiError } from '@/lib/api';
import { emailError } from '@/lib/validate';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Group, Row } from '@/ui/group';
import { Field, Input } from '@/ui/input';
import { resendConfirmation, sessionKeys, type User } from '@/features/session';
import { changeEmail } from '../api';

/** The account's email address: change it (with the password) or send the confirmation again. */
export function Email({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [email, setEmail] = useState(user.email ?? '');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const change = useMutation({
    mutationFn: () => changeEmail(email, password || null),
    onSuccess: (updated) => {
      queryClient.setQueryData(sessionKeys.me, updated);
      setPassword('');
      toast.success(`We sent a confirmation link to ${updated.email}.`);
    },
    onError: (failure) => setError(failure instanceof ApiError ? failure.message : 'That did not work.'),
  });
  const resend = useMutation({ mutationFn: resendConfirmation, onSuccess: () => toast.success('Link sent.') });
  const changed = email.trim().toLowerCase() !== (user.email ?? '');
  return (
    <Group title="Email">
      <Row
        stacked
        label={
          <span className="flex items-center gap-2">
            Address {user.email ? user.email_verified_at ? <Badge tone="ok">Confirmed</Badge> : <Badge tone="warn">Not confirmed</Badge> : null}
          </span>
        }
        hint="For password resets and support replies."
      >
        <form
          className="flex w-full max-w-[480px] flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            setError(null);
            change.mutate();
          }}
        >
          <Field label="Email address" error={emailError(email) ?? error}>
            {(props) => <Input {...props} type="email" value={email} onChange={(e) => setEmail(e.target.value)} />}
          </Field>
          {changed && !user.has_password && <p className="text-secondary text-warn">Set a password first, below.</p>}
          {changed && user.has_password && (
            <Field label="Current password">{(props) => <Input {...props} type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />}</Field>
          )}
          <div className="flex justify-end gap-2">
            {user.email && !user.email_verified_at && !changed && (
              <Button variant="ghost" onClick={() => resend.mutate()} loading={resend.isPending}>
                Send the link again
              </Button>
            )}
            <Button type="submit" loading={change.isPending} disabled={!user.has_password || !changed || !!emailError(email) || !email}>
              Change email
            </Button>
          </div>
        </form>
      </Row>
    </Group>
  );
}
