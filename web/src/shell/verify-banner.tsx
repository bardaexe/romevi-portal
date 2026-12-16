// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { toast } from 'sonner';
import { classNames } from '@/lib/class-names';
import { PAGE_COLUMN } from '@/lib/layout';
import { resendConfirmation, type User } from '@/features/session';

/** Until the account's email is confirmed: what that unlocks, and a button to send the link again. */
export function VerifyBanner({ user }: { user: User }) {
  const resend = useMutation({
    mutationFn: resendConfirmation,
    onSuccess: () => toast.success(`We sent a new link to ${user.email}.`),
  });
  if (user.email_verified_at) return null;
  return (
    <div className="border-b border-line">
      <div className={classNames(PAGE_COLUMN, 'flex items-center gap-2.5 py-3 text-secondary text-fg-2')}>
        <span aria-hidden className="size-2 shrink-0 rounded-full bg-warn" />
        {user.email ? (
          <span>
            Confirm your email ({user.email}) to create servers and assets.{' '}
            <button className="cursor-pointer font-medium text-accent-fg hover:underline" onClick={() => resend.mutate()} disabled={resend.isPending}>
              Send the link again
            </button>
          </span>
        ) : (
          <span>Add an email on your account page and confirm it to create servers and assets.</span>
        )}
      </div>
    </div>
  );
}
