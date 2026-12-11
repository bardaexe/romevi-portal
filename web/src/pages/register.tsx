import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Link } from 'react-router';
import { AvailabilityMark, useAvailability } from '@/components/availability';
import { ProviderButtons } from '@/components/providers';
import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/input';
import { AuthCard } from '@/layouts/auth-layout';
import { api, ApiError } from '@/lib/api';
import { keys, useProviders } from '@/lib/queries';
import type { User } from '@/lib/types';
import { useTitle } from '@/lib/use-title';
import { emailError, passwordError, usernameError } from '@/lib/validate';

export function RegisterPage() {
  useTitle('Create an account');
  const queryClient = useQueryClient();
  const { data: providers } = useProviders();
  const [username, setUsername] = useState('');
  const [email, setEmail] = useState('');
  const [nickname, setNickname] = useState('');
  const [password, setPassword] = useState('');
  const [serverError, setServerError] = useState<{ field: string; message: string } | null>(null);

  const uError = usernameError(username);
  const eError = emailError(email);
  const pError = passwordError(password, username);
  const uFree = useAvailability('username', username, !!username && !uError);
  const eFree = useAvailability('email', email, !!email && !eError);

  const submit = useMutation({
    mutationFn: () => api.post<{ user: User }>('/auth/register', { username, email, nickname: nickname || username, password }),
    onSuccess: (r) => queryClient.setQueryData(keys.me, r.user),
    onError: (e) => {
      if (!(e instanceof ApiError)) return setServerError({ field: 'form', message: 'Sign-up failed.' });
      const field = e.code.startsWith('username') || e.code === 'invalid_username' ? 'username' : e.code.startsWith('email') || e.code === 'invalid_email' ? 'email' : e.code === 'weak_password' ? 'password' : 'form';
      setServerError({ field, message: e.message });
    },
  });

  const errorFor = (field: string) => (serverError?.field === field ? serverError.message : null);
  const taken = uFree.data === false || eFree.data === false;

  return (
    <AuthCard title="Create your account" subtitle="One account for the portal, the launcher and every server.">
      <ProviderButtons />
      {!!providers?.length && (
        <div className="my-6 flex items-center gap-3 text-caption text-fg-4">
          <span className="h-px flex-1 bg-line" /> or with a password <span className="h-px flex-1 bg-line" />
        </div>
      )}
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          setServerError(null);
          submit.mutate();
        }}
      >
        <Field
          label="Username"
          hint="Unique, shown on your servers. Letters, digits and underscores."
          error={uError ?? errorFor('username') ?? (uFree.data === false ? 'That username is taken.' : null)}
          aside={<AvailabilityMark state={uFree.isFetching ? 'loading' : uFree.data} />}
        >
          {(p) => <Input {...p} autoComplete="username" value={username} onChange={(e) => setUsername(e.target.value)} maxLength={20} required autoFocus spellCheck={false} autoCapitalize="none" />}
        </Field>
        <Field
          label="Email"
          error={eError ?? errorFor('email') ?? (eFree.data === false ? 'An account already uses that email.' : null)}
          aside={<AvailabilityMark state={eFree.isFetching ? 'loading' : eFree.data} />}
        >
          {(p) => <Input {...p} type="email" autoComplete="email" value={email} onChange={(e) => setEmail(e.target.value)} required spellCheck={false} />}
        </Field>
        <Field label="Nickname" hint="What other players see. You can change it later.">
          {(p) => <Input {...p} autoComplete="nickname" value={nickname} placeholder={username || undefined} onChange={(e) => setNickname(e.target.value)} maxLength={32} />}
        </Field>
        <Field label="Password" hint="At least 10 characters. A few words make a strong one." error={pError ?? errorFor('password')}>
          {(p) => <Input {...p} type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} required />}
        </Field>
        {serverError?.field === 'form' && <p className="text-body text-bad">{serverError.message}</p>}
        <Button type="submit" variant="primary" size="lg" loading={submit.isPending} disabled={!!uError || !!eError || !!pError || taken} className="mt-1 w-full">
          Create account
        </Button>
      </form>
      <p className="mt-6 text-center text-body text-fg-3">
        Have an account?{' '}
        <Link to="/login" className="font-medium text-fg hover:text-accent-fg">
          Sign in
        </Link>
      </p>
    </AuthCard>
  );
}
