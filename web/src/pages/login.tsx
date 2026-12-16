// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Link } from 'react-router';
import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/input';
import { AuthCard } from '@/layouts/auth-layout';
import { api, ApiError } from '@/lib/api';
import { keys } from '@/lib/queries';
import type { User } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

export function LoginPage() {
  useTitle('Sign in');
  const queryClient = useQueryClient();
  const [login, setLogin] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);

  const submit = useMutation({
    mutationFn: () => api.post<{ user: User }>('/auth/login', { login, password }),
    onSuccess: (r) => queryClient.setQueryData(keys.me, r.user),
    onError: (e) => setError(e instanceof ApiError ? e.message : 'Sign-in failed.'),
  });

  return (
    <AuthCard title="Sign in" subtitle="Rage Online Modding Engine VI: manage your servers, assets and subscription.">
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          setError(null);
          submit.mutate();
        }}
      >
        <Field label="Username or email">
          {(p) => <Input {...p} autoComplete="username" value={login} onChange={(e) => setLogin(e.target.value)} required autoFocus />}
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
          {(p) => <Input {...p} type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} required />}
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
