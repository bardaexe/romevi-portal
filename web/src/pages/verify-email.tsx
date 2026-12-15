// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { CircleCheck, CircleX } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { Link } from 'react-router';
import { Spinner } from '@/components/ui/spinner';
import { AuthCard } from '@/layouts/auth-layout';
import { api } from '@/lib/api';
import { keys } from '@/lib/queries';
import { useTitle } from '@/lib/use-title';
import { useOneTimeToken } from './password';

export function VerifyEmailPage() {
  useTitle('Confirm email');
  const token = useOneTimeToken();
  const queryClient = useQueryClient();
  const verify = useMutation({
    mutationFn: () => api.post('/auth/email/verify', { token }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: keys.me }),
    onError: () => {},
  });
  const started = useRef(false);
  useEffect(() => {
    // Once, even under StrictMode's double effects: the token is single use.
    if (token && !started.current) {
      started.current = true;
      verify.mutate();
    }
  }, [token, verify]);

  if (verify.isSuccess) {
    return (
      <AuthCard title="Email confirmed">
        <p className="flex gap-3 text-body text-fg-3">
          <CircleCheck className="size-5 shrink-0 text-ok" /> You can now create servers and assets.
        </p>
        <Link to="/" className="mt-6 block text-center text-body font-medium text-accent-fg hover:text-accent-hover">
          Go to the portal
        </Link>
      </AuthCard>
    );
  }
  if (verify.isError || !token) {
    return (
      <AuthCard title="This link did not work">
        <p className="flex gap-3 text-body text-fg-3">
          <CircleX className="size-5 shrink-0 text-bad" />
          {verify.error?.message ?? 'The link is incomplete.'} Sign in and ask for a new one from the banner at the top.
        </p>
        <Link to="/" className="mt-6 block text-center text-body font-medium text-accent-fg hover:text-accent-hover">
          Go to the portal
        </Link>
      </AuthCard>
    );
  }
  return (
    <AuthCard title="Confirming your email">
      <Spinner className="text-fg-3" />
    </AuthCard>
  );
}
