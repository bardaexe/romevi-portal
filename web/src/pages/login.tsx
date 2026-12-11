import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { Link, useSearchParams } from 'react-router';
import { toast } from 'sonner';
import { ProviderButtons } from '@/components/providers';
import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/input';
import { AuthCard } from '@/layouts/auth-layout';
import { api, ApiError } from '@/lib/api';
import { keys, useProviders } from '@/lib/queries';
import type { User } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

const oauthErrors: Record<string, string> = {
  oauth_state: 'That sign-in link expired or was opened in another browser. Try again.',
  oauth_cancelled: 'Sign-in was cancelled.',
  oauth_failed: 'The provider did not confirm the sign-in. Try again.',
  disabled: 'This account is disabled. Contact support.',
};

export function LoginPage() {
  useTitle('Sign in');
  const queryClient = useQueryClient();
  const [params, setParams] = useSearchParams();
  const { data: providers } = useProviders();
  const [login, setLogin] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const code = params.get('error');
    if (code) {
      toast.error(oauthErrors[code] ?? 'Sign-in failed.');
      params.delete('error');
      setParams(params, { replace: true });
    }
  }, [params, setParams]);

  const submit = useMutation({
    mutationFn: () => api.post<{ user: User }>('/auth/login', { login, password }),
    onSuccess: (r) => queryClient.setQueryData(keys.me, r.user),
    onError: (e) => setError(e instanceof ApiError ? e.message : 'Sign-in failed.'),
  });

  return (
    <AuthCard title="Sign in" subtitle="Rage Online Modding Engine VI: manage your servers, assets and subscription.">
      <ProviderButtons />
      {!!providers?.length && (
        <div className="my-6 flex items-center gap-3 text-caption text-fg-4">
          <span className="h-px flex-1 bg-line" /> or <span className="h-px flex-1 bg-line" />
        </div>
      )}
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
            <Link to="/forgot-password" className="text-caption text-fg-3 hover:text-fg">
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
