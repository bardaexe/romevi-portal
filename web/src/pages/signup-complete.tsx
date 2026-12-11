import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { Link } from 'react-router';
import { AvailabilityMark, useAvailability } from '@/components/availability';
import { ProviderMark, providerName } from '@/components/providers';
import { Button } from '@/components/ui/button';
import { Field, Input } from '@/components/ui/input';
import { Spinner } from '@/components/ui/spinner';
import { AuthCard } from '@/layouts/auth-layout';
import { api, ApiError } from '@/lib/api';
import { keys } from '@/lib/queries';
import type { PendingSignup, User } from '@/lib/types';
import { useTitle } from '@/lib/use-title';
import { emailError, passwordError, usernameError } from '@/lib/validate';

export function SignupCompletePage() {
  useTitle('Finish signing up');
  const queryClient = useQueryClient();
  const pending = useQuery({ queryKey: ['signup'], queryFn: () => api.get<PendingSignup>('/auth/signup'), retry: false });
  const [username, setUsername] = useState('');
  const [nickname, setNickname] = useState('');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (pending.data) {
      setUsername((u) => u || pending.data.suggested_username || '');
      setNickname((n) => n || pending.data.display_name || '');
      setEmail((e) => e || pending.data.email || '');
    }
  }, [pending.data]);

  const uError = usernameError(username);
  const eError = emailError(email);
  const pError = passwordError(password, username);
  const uFree = useAvailability('username', username, !!username && !uError);

  const submit = useMutation({
    mutationFn: () => api.post<{ user: User }>('/auth/signup', { username, nickname: nickname || username, email: email || null, password: password || null }),
    onSuccess: (r) => queryClient.setQueryData(keys.me, r.user),
    onError: (e) => setError(e instanceof ApiError ? e.message : 'Sign-up failed.'),
  });

  if (pending.isPending) return <AuthCard title="Finish signing up"><Spinner className="text-fg-3" /></AuthCard>;
  if (pending.isError) {
    return (
      <AuthCard title="This sign-up expired" subtitle="Start again from the sign-in page.">
        <Link to="/login" className="text-body text-accent-fg hover:text-accent-hover">Back to sign in</Link>
      </AuthCard>
    );
  }
  const p = pending.data;
  return (
    <AuthCard title="Pick your username" subtitle="Last step: how LeonidaMP will know you.">
      <div className="mb-5 flex items-center gap-3 rounded-lg border border-line bg-fill-2 px-3 py-2.5 text-body">
        <ProviderMark provider={p.provider} />
        <span className="text-fg-3">
          Signed in with {providerName(p.provider)}
          {p.display_name && <> as <span className="text-fg">{p.display_name}</span></>}
        </span>
      </div>
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          setError(null);
          submit.mutate();
        }}
      >
        <Field label="Username" error={uError ?? (uFree.data === false ? 'That username is taken.' : null)} aside={<AvailabilityMark state={uFree.isFetching ? 'loading' : uFree.data} />}>
          {(f) => <Input {...f} value={username} onChange={(e) => setUsername(e.target.value)} maxLength={20} required autoFocus spellCheck={false} autoCapitalize="none" />}
        </Field>
        <Field label="Nickname">{(f) => <Input {...f} value={nickname} onChange={(e) => setNickname(e.target.value)} maxLength={32} placeholder={username || undefined} />}</Field>
        <Field
          label="Email"
          hint={p.email && email.toLowerCase() === p.email && p.email_verified ? `Confirmed by ${providerName(p.provider)}.` : 'Optional. For receipts, password resets and support.'}
          error={eError}
        >
          {(f) => <Input {...f} type="email" value={email} onChange={(e) => setEmail(e.target.value)} />}
        </Field>
        <Field label="Password" hint="Optional. Lets you sign in without the provider." error={pError}>
          {(f) => <Input {...f} type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} />}
        </Field>
        {error && <p className="text-body text-bad">{error}</p>}
        <Button type="submit" variant="primary" size="lg" loading={submit.isPending} disabled={!!uError || !!eError || !!pError || uFree.data === false || !username} className="w-full">
          Finish
        </Button>
      </form>
    </AuthCard>
  );
}
