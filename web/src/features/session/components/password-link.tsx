// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { Link } from 'react-router';
import { Button } from '@/ui/button';
import { forgotPassword } from '../api';

/** For an account without a password: the emailed link sets one. Nothing else proves whose account it is. */
export function PasswordLink({ email }: { email: string | null }) {
  const send = useMutation({ mutationFn: (address: string) => forgotPassword(address) });
  if (!email) {
    return (
      <p className="text-body text-fg-2">
        Your account has no password and no email address.{' '}
        <Link to="/support" className="font-medium text-accent-fg hover:underline">
          Ask support
        </Link>
        .
      </p>
    );
  }
  if (send.isSuccess) {
    return (
      <p role="status" className="text-body text-fg-2">
        The link is on its way to {email}. It works for an hour. Then sign in with your new password.
      </p>
    );
  }
  return (
    <div className="flex flex-col items-start gap-3">
      <p className="text-body text-fg-2">Your account has no password yet. We can email a link to {email} that sets one. It signs you out everywhere.</p>
      <Button loading={send.isPending} onClick={() => send.mutate(email)}>
        Email me the link
      </Button>
    </div>
  );
}
