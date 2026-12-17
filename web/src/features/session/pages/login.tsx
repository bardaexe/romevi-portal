// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '@/ui/button';
import { Field, Input } from '@/ui/input';
import { AuthCard } from '@/shell/auth-card';
import { ApiError } from '@/lib/api';
import { useTitle } from '@/lib/use-title';
import { sessionKeys, signIn } from '../api';

export function LoginPage() {
  useTitle('Sign in');
  const queryClient = useQueryClient();
  const [login, setLogin] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);

  const submit = useMutation({
    mutationFn: () => signIn(login, password),
    onSuccess: (result) => queryClient.setQueryData(sessionKeys.me, result.user),
    onError: (failure) => setError(failure instanceof ApiError ? failure.message : 'Sign-in failed.'),
  });

  return (
    <AuthCard title="Sign in" subtitle="Runtime Online Modding Engine VI: manage your servers, assets and subscription.">
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          setError(null);
          submit.mutate();
        }}
      >
        <Field label="Username or email">
          {(props) => <Input {...props} autoComplete="username" value={login} onChange={(e) => setLogin(e.target.value)} required autoFocus />}
        </Field>
        <Field
          label="Password"
          error={error}
          aside={
            <Link to="/forgot-password" className="text-caption text-fg-3 hover:text-fg pointer-coarse:-my-3.5 pointer-coarse:py-3.5 pointer-coarse:inline-block">
              Forgot it?
            </Link>
          }
        >
          {(props) => <Input {...props} type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} required />}
        </Field>
        <Button type="submit" variant="primary" size="lg" loading={submit.isPending} className="mt-1 w-full">
          Sign in
        </Button>
      </form>
      <p className="mt-6 text-center text-body text-fg-3">
        New to ROME VI?{' '}
        <Link to="/register" className="font-medium text-fg hover:text-accent-fg">
          Create an account
        </Link>
      </p>
    </AuthCard>
  );
}
