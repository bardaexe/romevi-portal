// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { Link } from 'react-router';
import { Button } from '@/ui/button';
import { Field, Input } from '@/ui/input';
import { Checkbox } from '@/ui/switch';
import { AuthCard } from '@/shell/auth-card';
import { ApiError } from '@/lib/api';
import { useTitle } from '@/lib/use-title';
import { TERMS_VERSION } from '@/lib/terms';
import { emailError, passwordError, USERNAME_MAX, usernameError } from '@/lib/validate';
import { register, sessionKeys } from '../api';
import { AvailabilityMark, useAvailability } from '../components/availability';
import { TermsCheckbox } from '../components/terms-checkbox';

export function RegisterPage() {
  useTitle('Create an account');
  const queryClient = useQueryClient();
  const [username, setUsername] = useState('');
  const [email, setEmail] = useState('');
  const [nickname, setNickname] = useState('');
  const [password, setPassword] = useState('');
  const [adult, setAdult] = useState(false);
  const adultNote = useId();
  const [terms, setTerms] = useState(false);
  const [serverError, setServerError] = useState<{ field: string; message: string } | null>(null);

  const uError = usernameError(username);
  const eError = emailError(email);
  const pError = passwordError(password, username);
  const uFree = useAvailability('username', username, !!username && !uError);
  const eFree = useAvailability('email', email, !!email && !eError);

  const submit = useMutation({
    mutationFn: () => register({ username, email, nickname: nickname || username, password, adult, terms: TERMS_VERSION }),
    onSuccess: (result) => queryClient.setQueryData(sessionKeys.me, result.user),
    onError: (error) => {
      if (!(error instanceof ApiError)) return setServerError({ field: 'form', message: 'Sign-up failed.' });
      const field = error.code === 'age_not_confirmed' ? 'adult' : error.code.startsWith('terms_') ? 'terms' : error.code.startsWith('username') || error.code === 'invalid_username' ? 'username' : error.code.startsWith('email') || error.code === 'invalid_email' ? 'email' : error.code === 'weak_password' ? 'password' : 'form';
      setServerError({ field, message: error.message });
    },
  });

  const errorFor = (field: string) => (serverError?.field === field ? serverError.message : null);
  const taken = uFree.data === false || eFree.data === false;

  return (
    <AuthCard title="Create your account" subtitle="One account for the portal, the launcher and every server. For people 18 and older.">
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          setServerError(null);
          if (!adult) return setServerError({ field: 'adult', message: 'ROME VI is for people 18 and older. Confirm it to sign up.' });
          if (!terms) return setServerError({ field: 'terms', message: 'Agree to the terms to sign up.' });
          submit.mutate();
        }}
      >
        <Field
          label="Username"
          hint="Unique, shown on your servers. Letters, digits and underscores."
          error={uError ?? errorFor('username') ?? (uFree.data === false ? 'That username is taken.' : null)}
          aside={<AvailabilityMark state={uFree.isFetching ? 'loading' : uFree.data} />}
        >
          {(props) => <Input {...props} autoComplete="username" value={username} onChange={(e) => setUsername(e.target.value)} maxLength={USERNAME_MAX} required autoFocus spellCheck={false} autoCapitalize="none" />}
        </Field>
        <Field
          label="Email"
          error={eError ?? errorFor('email') ?? (eFree.data === false ? 'An account already uses that email.' : null)}
          aside={<AvailabilityMark state={eFree.isFetching ? 'loading' : eFree.data} />}
        >
          {(props) => <Input {...props} type="email" autoComplete="email" value={email} onChange={(e) => setEmail(e.target.value)} required spellCheck={false} />}
        </Field>
        <Field label="Nickname" hint="What other players see. You can change it later.">
          {(props) => <Input {...props} autoComplete="nickname" value={nickname} placeholder={username || undefined} onChange={(e) => setNickname(e.target.value)} maxLength={32} />}
        </Field>
        <Field label="Password" hint="At least 10 characters. A few words make a strong one." error={pError ?? errorFor('password')}>
          {(props) => <Input {...props} type="password" autoComplete="new-password" value={password} onChange={(e) => setPassword(e.target.value)} required />}
        </Field>
        <div className="flex flex-col gap-1.5">
          <label className="flex cursor-pointer items-center gap-3 text-body text-fg pointer-coarse:min-h-11">
            <Checkbox
              label="I am 18 or older"
              checked={adult}
              onCheckedChange={(on) => {
                setAdult(on);
                if (on && serverError?.field === 'adult') setServerError(null);
              }}
              invalid={!!errorFor('adult')}
              describedBy={adultNote}
            />
            I am 18 or older
          </label>
          <p id={adultNote} className={errorFor('adult') ? 'text-caption leading-relaxed text-bad' : 'text-caption leading-relaxed text-fg-3'}>
            {errorFor('adult') ?? (
              <>
                ROME VI is for adults only, as GTA VI is rated for adults. See{' '}
                <Link to="/privacy#age" className="text-fg-2 underline underline-offset-2 hover:text-fg">
                  Privacy
                </Link>
                .
              </>
            )}
          </p>
        </div>
        <TermsCheckbox
          checked={terms}
          onChange={(on) => {
            setTerms(on);
            if (on && serverError?.field === 'terms') setServerError(null);
          }}
          error={errorFor('terms')}
        />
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
