// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { toast } from 'sonner';
import { ApiError } from '@/lib/api';
import { passwordError } from '@/lib/validate';
import { Button } from '@/ui/button';
import { Group, Row } from '@/ui/group';
import { Field, Input } from '@/ui/input';
import { sessionKeys, type User } from '@/features/session';
import { PasswordLink } from '@/features/session/ui';
import { accountKeys, changePassword } from '../api';

/** Change the password. An account that has none sets one with an emailed link. */
export function Password({ user }: { user: User }) {
  if (user.has_password) return <ChangePassword user={user} />;
  return (
    <Group title="Password">
      <Row stacked label="Set a password">
        <PasswordLink email={user.email} />
      </Row>
    </Group>
  );
}

function ChangePassword({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [error, setError] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: () => changePassword(current || null, next),
    onSuccess: () => {
      setCurrent('');
      setNext('');
      queryClient.invalidateQueries({ queryKey: sessionKeys.me });
      queryClient.invalidateQueries({ queryKey: accountKeys.sessions });
      toast.success('Password saved. Your other sessions were signed out.');
    },
    onError: (failure) => setError(failure instanceof ApiError ? failure.message : 'That did not work.'),
  });
  const local = passwordError(next, user.username);
  return (
    <Group title="Password">
      <Row stacked label="Change password" hint="Changing it signs you out everywhere else.">
        <form
          className="flex w-full max-w-[480px] flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            setError(null);
            save.mutate();
          }}
        >
          <Field label="Current password">{(props) => <Input {...props} type="password" autoComplete="current-password" value={current} onChange={(e) => setCurrent(e.target.value)} required />}</Field>
          <Field label="New password" hint="At least 10 characters." error={local ?? error}>
            {(props) => <Input {...props} type="password" autoComplete="new-password" value={next} onChange={(e) => setNext(e.target.value)} required />}
          </Field>
          <div className="flex justify-end">
            <Button type="submit" loading={save.isPending} disabled={!next || !!local}>
              Change password
            </Button>
          </div>
        </form>
      </Row>
    </Group>
  );
}
