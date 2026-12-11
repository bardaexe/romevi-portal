import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Monitor } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { toast } from 'sonner';
import { ProviderMark, providerName } from '@/components/providers';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardBody, CardHeader } from '@/components/ui/card';
import { Confirm } from '@/components/ui/dialog';
import { Field, Input } from '@/components/ui/input';
import { PageHeader } from '@/layouts/app-shell';
import { api, ApiError, navigateToApi } from '@/lib/api';
import { ago, date, device } from '@/lib/format';
import { keys, useIdentities, useMe, useProviders, useSessions } from '@/lib/queries';
import type { User } from '@/lib/types';
import { useTitle } from '@/lib/use-title';
import { emailError, passwordError } from '@/lib/validate';

function Profile({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [nickname, setNickname] = useState(user.nickname);
  const save = useMutation({
    mutationFn: () => api.patch<User>('/account/profile', { nickname }),
    onSuccess: (u) => {
      queryClient.setQueryData(keys.me, u);
      toast.success('Nickname saved.');
    },
  });
  return (
    <Card>
      <CardHeader title="Profile" description={`@${user.username} · member since ${date(user.created_at)}`} />
      <CardBody>
        <form
          className="flex items-end gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            save.mutate();
          }}
        >
          <div className="flex-1">
            <Field label="Nickname">{(p) => <Input {...p} value={nickname} maxLength={32} onChange={(e) => setNickname(e.target.value)} />}</Field>
          </div>
          <Button type="submit" variant="primary" loading={save.isPending} disabled={!nickname.trim() || nickname === user.nickname}>
            Save
          </Button>
        </form>
      </CardBody>
    </Card>
  );
}

function Email({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [email, setEmail] = useState(user.email ?? '');
  const [password, setPassword] = useState('');
  const [error, setError] = useState<string | null>(null);
  const change = useMutation({
    mutationFn: () => api.post<User>('/account/email', { email, password: password || null }),
    onSuccess: (u) => {
      queryClient.setQueryData(keys.me, u);
      setPassword('');
      toast.success(`We sent a confirmation link to ${u.email}.`);
    },
    onError: (e) => setError(e instanceof ApiError ? e.message : 'That did not work.'),
  });
  const resend = useMutation({ mutationFn: () => api.post('/auth/email/resend'), onSuccess: () => toast.success('Link sent.') });
  const changed = email.trim().toLowerCase() !== (user.email ?? '');
  return (
    <Card>
      <CardHeader
        title="Email"
        description="For password resets and support replies."
        action={user.email ? user.email_verified_at ? <Badge tone="ok">Confirmed</Badge> : <Badge tone="warn">Not confirmed</Badge> : null}
      />
      <CardBody>
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            setError(null);
            change.mutate();
          }}
        >
          <Field label="Address" error={emailError(email) ?? error}>
            {(p) => <Input {...p} type="email" value={email} onChange={(e) => setEmail(e.target.value)} />}
          </Field>
          {changed && user.has_password && (
            <Field label="Current password">{(p) => <Input {...p} type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />}</Field>
          )}
          <div className="flex justify-end gap-2">
            {user.email && !user.email_verified_at && !changed && (
              <Button variant="ghost" onClick={() => resend.mutate()} loading={resend.isPending}>
                Send the link again
              </Button>
            )}
            <Button type="submit" variant="primary" loading={change.isPending} disabled={!changed || !!emailError(email) || !email}>
              Change email
            </Button>
          </div>
        </form>
      </CardBody>
    </Card>
  );
}

function Password({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [current, setCurrent] = useState('');
  const [next, setNext] = useState('');
  const [error, setError] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: () => api.post('/account/password', { current_password: current || null, new_password: next }),
    onSuccess: () => {
      setCurrent('');
      setNext('');
      queryClient.invalidateQueries({ queryKey: keys.me });
      queryClient.invalidateQueries({ queryKey: keys.sessions });
      toast.success('Password saved. Your other sessions were signed out.');
    },
    onError: (e) => setError(e instanceof ApiError ? e.message : 'That did not work.'),
  });
  const local = passwordError(next, user.username);
  return (
    <Card>
      <CardHeader title="Password" description={user.has_password ? 'Changing it signs you out everywhere else.' : 'Set one to sign in without Google, Discord or Steam.'} />
      <CardBody>
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            setError(null);
            save.mutate();
          }}
        >
          {user.has_password && (
            <Field label="Current password">{(p) => <Input {...p} type="password" autoComplete="current-password" value={current} onChange={(e) => setCurrent(e.target.value)} required />}</Field>
          )}
          <Field label="New password" hint="At least 10 characters." error={local ?? error}>
            {(p) => <Input {...p} type="password" autoComplete="new-password" value={next} onChange={(e) => setNext(e.target.value)} required />}
          </Field>
          <div className="flex justify-end">
            <Button type="submit" variant="primary" loading={save.isPending} disabled={!next || !!local}>
              {user.has_password ? 'Change password' : 'Set password'}
            </Button>
          </div>
        </form>
      </CardBody>
    </Card>
  );
}

function Linked({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const { data: providers } = useProviders();
  const identities = useIdentities();
  const unlink = useMutation({
    mutationFn: (p: string) => api.delete(`/account/identities/${p}`),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.identities });
      queryClient.invalidateQueries({ queryKey: keys.me });
    },
  });
  const all = [...new Set([...(providers ?? []), ...(identities.data?.map((i) => i.provider) ?? [])])];
  if (!all.length) return null;
  return (
    <Card>
      <CardHeader title="Sign-in methods" description="Link accounts to sign in with them. Linking never merges two LeonidaMP accounts." />
      <div className="divide-y divide-line">
        {all.map((p) => {
          const linked = identities.data?.find((i) => i.provider === p);
          const last = (identities.data?.length ?? 0) === 1 && !user.has_password;
          return (
            <div key={p} className="flex items-center gap-3 px-5 py-3.5">
              <ProviderMark provider={p} />
              <div className="min-w-0 flex-1">
                <div className="text-sm font-medium">{providerName(p)}</div>
                <div className="truncate text-[13px] text-muted">{linked ? `${linked.display_name ?? 'Linked'} · since ${date(linked.created_at)}` : 'Not linked'}</div>
              </div>
              {linked ? (
                <Button size="sm" variant="ghost" disabled={last} title={last ? 'Set a password first' : undefined} loading={unlink.isPending && unlink.variables === p} onClick={() => unlink.mutate(p)}>
                  Unlink
                </Button>
              ) : (
                providers?.includes(p) && (
                  <Button size="sm" onClick={() => navigateToApi(`/auth/oauth/${p}/start?intent=link`)}>
                    Link
                  </Button>
                )
              )}
            </div>
          );
        })}
      </div>
    </Card>
  );
}

function Sessions() {
  const queryClient = useQueryClient();
  const sessions = useSessions();
  const end = useMutation({
    mutationFn: (id: string) => api.delete(`/account/sessions/${id}`),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: keys.sessions }),
  });
  const others = useMutation({
    mutationFn: () => api.delete('/account/sessions/others'),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.sessions });
      toast.success('Signed out everywhere else.');
    },
  });
  const list = sessions.data ?? [];
  return (
    <Card>
      <CardHeader
        title="Sessions"
        description="Where your account is signed in."
        action={list.length > 1 && <Button size="sm" variant="ghost" loading={others.isPending} onClick={() => others.mutate()}>Sign out others</Button>}
      />
      <div className="divide-y divide-line">
        {list.map((s) => (
          <div key={s.id} className="flex items-center gap-3 px-5 py-3.5">
            <Monitor className="size-4 text-muted" />
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2 text-sm font-medium">
                {device(s.user_agent)} {s.current && <Badge tone="ok">This device</Badge>}
              </div>
              <div className="tabular truncate text-[13px] text-muted">
                {s.ip ?? 'unknown address'} · active {ago(s.last_seen_at)}
              </div>
            </div>
            {!s.current && (
              <Button size="sm" variant="ghost" loading={end.isPending && end.variables === s.id} onClick={() => end.mutate(s.id)}>
                Sign out
              </Button>
            )}
          </div>
        ))}
      </div>
    </Card>
  );
}

function DeleteAccount({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState('');
  const [password, setPassword] = useState('');
  const remove = useMutation({
    mutationFn: () => api.delete('/account', { confirm, password: password || null }),
    onSuccess: () => {
      queryClient.clear();
      navigate('/login');
      toast.success('Your account was deleted.');
    },
  });
  return (
    <Card className="border-danger/20">
      <CardHeader title="Delete account" description="Deletes your servers, assets, tickets and sessions. Cannot be undone." action={<Button variant="danger" size="sm" onClick={() => setOpen(true)}>Delete account</Button>} />
      <Confirm
        open={open}
        onOpenChange={setOpen}
        title="Delete your account?"
        description="Every server stops being licensed and every asset is deleted."
        confirmLabel="Delete forever"
        loading={remove.isPending}
        confirmDisabled={confirm.trim().toLowerCase() !== user.username || (user.has_password && !password)}
        onConfirm={() => remove.mutate()}
      >
        <div className="flex flex-col gap-3">
          <Field label={`Type ${user.username} to confirm`}>{(p) => <Input {...p} value={confirm} onChange={(e) => setConfirm(e.target.value)} autoComplete="off" />}</Field>
          {user.has_password && <Field label="Password">{(p) => <Input {...p} type="password" value={password} onChange={(e) => setPassword(e.target.value)} />}</Field>}
        </div>
      </Confirm>
    </Card>
  );
}

const linkErrors: Record<string, string> = {
  taken: 'That account is already linked to another LeonidaMP account.',
  already_linked: 'You already linked an account from that provider. Unlink it first.',
};

export function AccountPage() {
  useTitle('Account');
  const { data: user } = useMe();
  const queryClient = useQueryClient();
  const [params, setParams] = useSearchParams();
  useEffect(() => {
    const linked = params.get('linked');
    const error = params.get('link_error');
    if (!linked && !error) return;
    if (linked) {
      toast.success(`${providerName(linked)} is linked.`);
      queryClient.invalidateQueries({ queryKey: keys.identities });
      queryClient.invalidateQueries({ queryKey: keys.me });
    }
    if (error) toast.error(linkErrors[error] ?? 'Linking failed.');
    setParams({}, { replace: true });
  }, [params, setParams, queryClient]);

  if (!user) return null;
  return (
    <>
      <PageHeader title="Account" />
      <div className="grid gap-6 lg:grid-cols-2">
        <div className="flex flex-col gap-6">
          <Profile user={user} />
          <Email user={user} />
          <Password user={user} />
        </div>
        <div className="flex flex-col gap-6">
          <Linked user={user} />
          <Sessions />
          <DeleteAccount user={user} />
        </div>
      </div>
    </>
  );
}
