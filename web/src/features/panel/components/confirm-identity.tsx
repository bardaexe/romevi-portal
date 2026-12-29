// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { ApiError } from '@/lib/api';
import { sentence } from '@/lib/feedback';
import { Button } from '@/ui/button';
import { Dialog } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { confirmSession, useMe } from '@/features/session';
import { PasswordLink } from '@/features/session/ui';
import { settle, useIsAskedHere } from '../confirmation';

/** Asks for the password when an action needs it, then the action goes on. One belongs in the page, and one in each dialog that starts such an action. */
export function ConfirmIdentity() {
  return useIsAskedHere() ? <Question /> : null;
}

/** Gives the keyboard back to where it was, such as the console's line: whoever typed there goes on typing. */
function useReturnedFocus() {
  const [before] = useState(() => document.activeElement);
  useEffect(
    () => () => {
      // Once the dialog is gone and the control it waited for can be used again.
      setTimeout(() => {
        if (document.activeElement === document.body && before instanceof HTMLElement && before.isConnected) before.focus();
      });
    },
    [before],
  );
}

function Question() {
  const { data: me } = useMe();
  const [password, setPassword] = useState('');
  useReturnedFocus();
  const confirm = useMutation({
    mutationFn: () => confirmSession(password),
    onSuccess: () => settle(true),
    // Shown at the field.
    onError: () => setPassword(''),
  });
  const { error } = confirm;
  const giveUp = () => settle(false);
  if (me?.has_password === false) {
    return (
      <Dialog open onOpenChange={giveUp} title="Set a password first" description="This needs your password.">
        <div className="pb-5">
          <PasswordLink email={me.email} />
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog
      open
      onOpenChange={giveUp}
      title="Enter your password"
      description="This can change your whole server. You are not asked again for 15 minutes."
      footer={
        <>
          <Button variant="ghost" onClick={giveUp}>
            Cancel
          </Button>
          <Button variant="primary" type="submit" form="confirm-identity" disabled={!password} loading={confirm.isPending}>
            Continue
          </Button>
        </>
      }
    >
      <form
        id="confirm-identity"
        onSubmit={(e) => {
          e.preventDefault();
          // A dialog around this one may be a form too.
          e.stopPropagation();
          if (password && !confirm.isPending) confirm.mutate();
        }}
      >
        <Field label="Password" error={error && (error instanceof ApiError ? sentence(error.message) : 'That did not work.')}>
          {(props) => <Input {...props} type="password" autoComplete="current-password" autoFocus value={password} onChange={(e) => setPassword(e.target.value)} />}
        </Field>
      </form>
    </Dialog>
  );
}
