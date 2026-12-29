// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useNavigate } from 'react-router';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Confirm } from '@/ui/dialog';
import { Group, Row } from '@/ui/group';
import { Field, Input } from '@/ui/input';
import type { User } from '@/features/session';
import { PasswordLink } from '@/features/session/ui';
import { deleteAccount } from '../api';

/** Deletes the account and everything in it, after typing the username and the password. */
export function DeleteAccount({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState('');
  const [password, setPassword] = useState('');
  const remove = useMutation({
    mutationFn: () => deleteAccount(confirm, password || null),
    onSuccess: () => {
      queryClient.clear();
      navigate('/login');
      toast.success('Your account was deleted.');
    },
  });
  return (
    <Group title="Danger zone">
      <Row label="Delete account" hint="Deletes your servers, tickets, sessions, gameplay telemetry and everything else on your account. Cannot be undone.">
        <Button variant="danger" onClick={() => setOpen(true)}>
          Delete account
        </Button>
      </Row>
      <Confirm
        open={open}
        onOpenChange={setOpen}
        title="Delete your account?"
        description="Every server stops being licensed and every asset is deleted."
        confirmLabel="Delete forever"
        loading={remove.isPending}
        confirmDisabled={confirm.trim().toLowerCase() !== user.username || !password}
        onConfirm={() => remove.mutate()}
      >
        <div className="flex flex-col gap-3">
          <Field label={`Type ${user.username} to confirm`}>{(props) => <Input {...props} value={confirm} onChange={(e) => setConfirm(e.target.value)} autoComplete="off" />}</Field>
          {user.has_password ? (
            <Field label="Password">{(props) => <Input {...props} type="password" value={password} onChange={(e) => setPassword(e.target.value)} />}</Field>
          ) : (
            <PasswordLink email={user.email} />
          )}
        </div>
      </Confirm>
    </Group>
  );
}
