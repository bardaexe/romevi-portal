// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { MailCheck } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Field, Input } from '@/ui/input';
import { AuthCard } from '@/shell/auth-card';
import { ApiError } from '@/lib/api';
import { useTitle } from '@/lib/use-title';
import { passwordError } from '@/lib/validate';
import { forgotPassword, resetPassword } from '../api';

export function ForgotPasswordPage() {
  useTitle('Forgot password');
  const [email, setEmail] = useState('');
  const send = useMutation({ mutationFn: () => forgotPassword(email) });
  if (send.isSuccess) {
    return (
      <AuthCard title="Check your inbox">
        <div className="flex gap-3 text-body leading-relaxed text-fg-3">
          <MailCheck className="mt-0.5 size-5 shrink-0 text-accent-fg" />
          <p>
            If an account uses <span className="text-fg">{email}</span>, a reset link is on its way. It works once and expires in an hour.
          </p>
        </div>
        <Link to="/login" className="mt-6 block text-center text-body text-fg-3 hover:text-fg">
          Back to sign in
        </Link>
      </AuthCard>
    );
  }
  return (
    <AuthCard title="Reset your password" subtitle="We will email you a link to set a new one.">
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          send.mutate();
        }}
      >
        <Field label="Email">{(props) => <Input {...props} type="email" autoComplete="email" value={email} onChange={(e) => setEmail(e.target.value)} required autoFocus />}</Field>
        <Button type="submit" variant="primary" size="lg" loading={send.isPending} className="w-full">
          Send reset link
        </Button>
      </form>
      <Link to="/login" className="mt-6 block text-center text-body text-fg-3 hover:text-fg">
        Back to sign in
      </Link>
    </AuthCard>
  );
}

/** Reads the token once, then drops it from the address bar (and so from history and referrers). */
export function useOneTimeToken(): string | null {
  const [token] = useState(() => new URLSearchParams(window.location.search).get('token'));
  useEffect(() => {
    if (token) window.history.replaceState(null, '', window.location.pathname);
  }, [token]);
  return token;
}

export function ResetPasswordPage() {
  useTitle('New password');
  const token = useOneTimeToken();
  const navigate = useNavigate();
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const reset = useMutation({
    mutationFn: () => resetPassword(token, password),
    onSuccess: () => {
      toast.success('Password changed. Sign in with the new one.');
      navigate('/login', { replace: true });
    },
    onError: (failure) => setError(failure instanceof ApiError ? failure.message : 'The reset failed.'),
  });
  if (!token) {
    return (
      <AuthCard title="Link incomplete" subtitle="Open the link from the email again, or ask for a new one.">
        <Link to="/forgot-password" className="text-body text-accent-fg hover:text-accent-hover">
          Send a new link
        </Link>
      </AuthCard>
    );
  }
  const local = passwordError(password, '');
  return (
    <AuthCard title="Choose a new password" subtitle="This signs you out everywhere else.">
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          setError(null);
          reset.mutate();
        }}
      >
        <Field label="New password" hint="At least 10 characters." error={local ?? error}>
          {(props) => <Input {...props} type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} required autoFocus />}
        </Field>
        <Button type="submit" variant="primary" size="lg" loading={reset.isPending} disabled={!!local} className="w-full">
          Set password
        </Button>
      </form>
    </AuthCard>
  );
}
