// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQuery } from '@tanstack/react-query';
import { CircleCheck, CircleX, MonitorDown } from 'lucide-react';
import { useEffect } from 'react';
import { Navigate, useSearchParams } from 'react-router';
import { Button } from '@/components/ui/button';
import { Spinner } from '@/components/ui/spinner';
import { AuthCard } from '@/layouts/auth-layout';
import { api } from '@/lib/api';
import { PENDING_AUTHORIZE } from '@/lib/oauth';
import { useMe } from '@/lib/queries';
import { useTitle } from '@/lib/use-title';

/** What the API says about an authorization request (routes/oauth.rs `Checked`). */
type Checked =
  | { status: 'ask'; client_id: string; client_name: string; scope: string[] }
  | { status: 'refused'; error: string; message: string }
  | { status: 'redirect'; redirect: string };

/** What each scope lets a program do, in the words the person approves. */
const SCOPES: Record<string, string> = {
  launcher: 'See your username, nickname and roles, share your benchmark sessions and, later, join servers as you.',
};

/**
 * The portal's OAuth 2.0 authorization page (routes/oauth.rs). A program such as the ROME VI
 * launcher opens it with a standard authorization request; the person signs in, approves or
 * declines, and the browser goes back to the program with a one-time code or the refusal.
 */
export function OAuthAuthorizePage() {
  useTitle('Sign in a program');
  const [params] = useSearchParams();
  const query = params.toString();
  const { data: user, isPending: userPending } = useMe();
  const checked = useQuery({
    queryKey: ['oauth-authorize', query],
    queryFn: ({ signal }) => api.get<Checked>(`/oauth/authorize?${query}`, signal),
    retry: false,
    staleTime: Infinity,
  });
  const answer = useMutation({
    mutationFn: (approve: boolean) => api.post<{ redirect: string }>('/oauth/authorize', { ...Object.fromEntries(params), approve }),
    onSuccess: (r) => window.location.assign(r.redirect),
    onError: () => {},
  });

  const request = checked.data;
  useEffect(() => {
    // A refusal the program handles goes straight back to it.
    if (request?.status === 'redirect') window.location.assign(request.redirect);
  }, [request]);
  useEffect(() => {
    if (user) sessionStorage.removeItem(PENDING_AUTHORIZE);
  }, [user]);

  if (userPending || checked.isPending || request?.status === 'redirect') {
    return (
      <AuthCard title="Sign in a program">
        <Spinner className="text-fg-3" />
      </AuthCard>
    );
  }
  if (!request || request.status === 'refused') {
    return (
      <AuthCard title="This link did not work">
        <p className="flex gap-3 text-body text-fg-3">
          <CircleX className="size-5 shrink-0 text-bad" />
          {request?.message ?? 'The portal could not read this request.'} Start the sign-in again from the program.
        </p>
      </AuthCard>
    );
  }
  if (!user) {
    // Kept in case the person makes an account on the way, which ends on the front page.
    sessionStorage.setItem(PENDING_AUTHORIZE, query);
    return <Navigate to={`/login?next=${encodeURIComponent(`/oauth/authorize?${query}`)}`} replace />;
  }
  if (answer.isSuccess) {
    return (
      <AuthCard title={`${request.client_name} signed in`}>
        <p className="flex gap-3 text-body text-fg-3">
          <CircleCheck className="size-5 shrink-0 text-ok" /> You can close this tab and go back to the program.
        </p>
      </AuthCard>
    );
  }
  return (
    <AuthCard title={`Sign in the ${request.client_name}`} subtitle={`As ${user.nickname} (${user.username})`}>
      <p className="flex gap-3 text-body text-fg-3">
        <MonitorDown className="size-5 shrink-0 text-accent" />
        The {request.client_name} on this computer asked to sign in to your account.
      </p>
      <ul className="mt-4 list-disc space-y-1 ps-11 text-body text-fg-2">
        {request.scope.map((s) => (
          <li key={s}>{SCOPES[s] ?? s}</li>
        ))}
        <li>It cannot change your password, email or account.</li>
      </ul>
      {answer.isError && <p className="mt-4 text-body text-bad">{answer.error.message}</p>}
      <div className="mt-6 flex flex-col gap-2">
        <Button variant="primary" size="lg" className="w-full" loading={answer.isPending && answer.variables} onClick={() => answer.mutate(true)}>
          Allow
        </Button>
        <Button variant="ghost" size="lg" className="w-full" loading={answer.isPending && !answer.variables} onClick={() => answer.mutate(false)}>
          Decline
        </Button>
      </div>
      <p className="mt-4 text-caption text-fg-4">Only allow it if you just pressed Sign in in the program yourself. You can sign it out from your account page.</p>
    </AuthCard>
  );
}
