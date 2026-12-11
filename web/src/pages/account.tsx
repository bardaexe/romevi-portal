import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { toast } from 'sonner';
import { ProviderMark, providerName } from '@/components/providers';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { FlatGroups, Group, Row } from '@/components/ui/group';
import { Confirm } from '@/components/ui/dialog';
import { Field, Input } from '@/components/ui/input';
import { PageHeader } from '@/layouts/app-shell';
import { api, ApiError, navigateToApi } from '@/lib/api';
import { ago, date, device } from '@/lib/format';
import { keys, useBenchSessions, useIdentities, useLaunchers, useMe, useProviders, useSessions } from '@/lib/queries';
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
    <Group title="Profile">
      <Row label="Username" hint={`Member since ${date(user.created_at)}. Usernames can't be changed.`}>
        <span className="font-mono text-body text-fg-2">@{user.username}</span>
      </Row>
      <Row label="Nickname" hint="The name people see in the portal and the server list.">
        <form
          className="flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            save.mutate();
          }}
        >
          <Input aria-label="Nickname" className="w-48" value={nickname} maxLength={32} onChange={(e) => setNickname(e.target.value)} />
          <Button type="submit" loading={save.isPending} disabled={!nickname.trim() || nickname === user.nickname}>
            Save
          </Button>
        </form>
      </Row>
    </Group>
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
    <Group title="Email">
      <Row
        stacked
        label={
          <span className="flex items-center gap-2">
            Address {user.email ? user.email_verified_at ? <Badge tone="ok">Confirmed</Badge> : <Badge tone="warn">Not confirmed</Badge> : null}
          </span>
        }
        hint="For password resets and support replies."
      >
        <form
          className="flex w-full max-w-[480px] flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            setError(null);
            change.mutate();
          }}
        >
          <Field label="Email address" error={emailError(email) ?? error}>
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
            <Button type="submit" loading={change.isPending} disabled={!changed || !!emailError(email) || !email}>
              Change email
            </Button>
          </div>
        </form>
      </Row>
    </Group>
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
    <Group title="Password">
      <Row stacked label={user.has_password ? 'Change password' : 'Set a password'} hint={user.has_password ? 'Changing it signs you out everywhere else.' : 'Set one to sign in without Google, Discord or Steam.'}>
        <form
          className="flex w-full max-w-[480px] flex-col gap-4"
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
            <Button type="submit" loading={save.isPending} disabled={!next || !!local}>
              {user.has_password ? 'Change password' : 'Set password'}
            </Button>
          </div>
        </form>
      </Row>
    </Group>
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
    <Group title="Sign-in methods" description="Link accounts to sign in with them. Linking never merges two ROME VI accounts.">
        {all.map((p) => {
          const linked = identities.data?.find((i) => i.provider === p);
          const last = (identities.data?.length ?? 0) === 1 && !user.has_password;
          return (
            <Row
              key={p}
              label={
                <span className="flex items-center gap-3">
                  <ProviderMark provider={p} />
                  {providerName(p)}
                </span>
              }
              hint={linked ? `${linked.display_name ?? 'Linked'} · since ${date(linked.created_at)}` : 'Not linked'}
            >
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
            </Row>
          );
        })}
    </Group>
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
    <Group
      title="Sessions"
      description="Where your account is signed in."
      action={list.length > 1 && <Button size="sm" variant="ghost" loading={others.isPending} onClick={() => others.mutate()}>Sign out others</Button>}
    >
      {list.map((s) => (
        <Row
          key={s.id}
          label={
            <span className="flex items-center gap-2">
              {device(s.user_agent)} {s.current && <Badge tone="ok">This device</Badge>}
            </span>
          }
          hint={<span className="tabular-nums">{s.ip ? `${s.ip} · ` : ''}active {ago(s.last_seen_at)}</span>}
        >
          {!s.current && (
            <Button size="sm" variant="ghost" loading={end.isPending && end.variables === s.id} onClick={() => end.mutate(s.id)}>
              Sign out
            </Button>
          )}
        </Row>
      ))}
    </Group>
  );
}

function Launchers() {
  const queryClient = useQueryClient();
  const launchers = useLaunchers();
  const end = useMutation({
    mutationFn: (id: string) => api.delete(`/launcher/signins/${id}`),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: keys.launchers }),
  });
  const list = launchers.data ?? [];
  return (
    <Group title="Launchers" description="ROME VI launchers signed in to your account. Changing your password signs them all out.">
      {list.length === 0 && <Row label="None" hint="Sign in from the launcher's Account settings." />}
      {list.map((l) => (
        <Row key={l.id} label={l.device ?? 'Launcher'} hint={<span className="tabular-nums">signed in {date(l.created_at)} · active {ago(l.last_seen_at)}</span>}>
          <Button size="sm" variant="ghost" loading={end.isPending && end.variables === l.id} onClick={() => end.mutate(l.id)}>
            Sign out
          </Button>
        </Row>
      ))}
    </Group>
  );
}

function BenchSessions() {
  const queryClient = useQueryClient();
  const sessions = useBenchSessions();
  const [open, setOpen] = useState(false);
  const remove = useMutation({
    mutationFn: () => api.delete<{ removed: number }>('/bench/mine'),
    onSuccess: (r) => {
      queryClient.invalidateQueries({ queryKey: keys.bench });
      setOpen(false);
      toast.success(`Removed ${r.removed} shared ${r.removed === 1 ? 'session' : 'sessions'}.`);
    },
  });
  const count = sessions.data?.length ?? 0;
  const latest = sessions.data?.[0];
  return (
    <Group title="Benchmark" description="Play sessions you shared from the launcher. They count, without your name, in the published numbers.">
      <Row label={`${count} shared ${count === 1 ? 'session' : 'sessions'}`} hint={latest ? `Latest ${ago(latest.created_at)}` : undefined}>
        {count > 0 && (
          <Button size="sm" variant="ghost" onClick={() => setOpen(true)}>
            Remove all
          </Button>
        )}
      </Row>
      <Confirm
        open={open}
        onOpenChange={setOpen}
        title="Remove your shared sessions?"
        description="They leave the published numbers at the next update. You can share new sessions later."
        confirmLabel="Remove"
        loading={remove.isPending}
        onConfirm={() => remove.mutate()}
      />
    </Group>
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
    <Group title="Danger zone">
      <Row label="Delete account" hint="Deletes your servers, assets, tickets and sessions. Cannot be undone.">
        <Button variant="danger" onClick={() => setOpen(true)}>
          Delete account
        </Button>
      </Row>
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
    </Group>
  );
}

const linkErrors: Record<string, string> = {
  taken: 'That account is already linked to another ROME VI account.',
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
      <FlatGroups>
        <Profile user={user} />
        <Email user={user} />
        <Password user={user} />
        <Linked user={user} />
        <Sessions />
        <Launchers />
        <BenchSessions />
        <DeleteAccount user={user} />
      </FlatGroups>
    </>
  );
}
