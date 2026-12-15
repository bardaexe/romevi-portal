// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { LogOut } from 'lucide-react';
import { toast } from 'sonner';
import { Avatar } from '@/components/ui/avatar';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { FlatGroups, Group, Row } from '@/components/ui/group';
import { Confirm } from '@/components/ui/dialog';
import { Field, Input, Textarea } from '@/components/ui/input';
import { Switch } from '@/components/ui/switch';
import { PageHeader } from '@/layouts/app-shell';
import { api, ApiError, upload } from '@/lib/api';
import { ago, date, device } from '@/lib/format';
import { keys, useBenchSessions, useLaunchers, useMe, useProfileShares, useSessions } from '@/lib/queries';
import { PROFILE_FIELDS, shareSummary } from '@/lib/sharing';
import type { Audience, Privacy, ProfileField, ProfileShares, User } from '@/lib/types';
import { useTitle } from '@/lib/use-title';
import { emailError, passwordError } from '@/lib/validate';

const PICTURE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];
const PICTURE_MAX = 4 * 1024 * 1024;

function Picture({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const input = useRef<HTMLInputElement>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const saved = (u: User, message: string) => {
    queryClient.setQueryData(keys.me, u);
    toast.success(message);
  };
  const change = useMutation({
    mutationFn: (file: File) => upload<User>('/account/avatar', file, setProgress),
    onSuccess: (u) => saved(u, 'Profile picture saved.'),
    onError: (e) => toast.error(e instanceof ApiError ? e.message : 'The picture could not be saved.'),
    onSettled: () => setProgress(null),
  });
  const remove = useMutation({
    mutationFn: () => api.delete<User>('/account/avatar'),
    onSuccess: (u) => saved(u, 'Profile picture removed.'),
  });
  const choose = (file: File | undefined) => {
    if (!file) return;
    if (!PICTURE_TYPES.includes(file.type)) return toast.error('Choose a PNG, JPEG, WebP or GIF picture.');
    if (file.size > PICTURE_MAX) return toast.error('That picture is over 4 MB. Choose a smaller one.');
    change.mutate(file);
  };
  const confirmed = !!user.email_verified_at;
  return (
    <Row
      label="Picture"
      hint={
        confirmed
          ? 'PNG, JPEG, WebP or GIF, up to 4 MB. It is cropped to a square and shown to everyone.'
          : 'Confirm your email to add a profile picture.'
      }
    >
      <div className="flex items-center gap-3">
        <Avatar name={user.nickname} url={user.avatar_url} className="size-12 text-lead" />
        <input
          ref={input}
          type="file"
          accept={PICTURE_TYPES.join(',')}
          className="hidden"
          onChange={(e) => {
            choose(e.target.files?.[0]);
            e.target.value = '';
          }}
        />
        <Button
          variant="secondary"
          disabled={!confirmed || remove.isPending}
          loading={change.isPending}
          onClick={() => input.current?.click()}
        >
          {change.isPending && progress !== null && progress < 1
            ? `Uploading ${Math.round(progress * 100)}%`
            : user.avatar_url
              ? 'Change picture'
              : 'Add picture'}
        </Button>
        {user.avatar_url && (
          <Button variant="ghost" loading={remove.isPending} disabled={change.isPending} onClick={() => remove.mutate()}>
            Remove
          </Button>
        )}
      </div>
    </Row>
  );
}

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
    <Group title="You">
      <Picture user={user} />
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
      <About user={user} />
    </Group>
  );
}

function About({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const [about, setAbout] = useState(user.about);
  const save = useMutation({
    mutationFn: () => api.patch<User>('/account/profile', { about }),
    onSuccess: (u) => {
      queryClient.setQueryData(keys.me, u);
      void queryClient.invalidateQueries({ queryKey: ['profile'] });
      toast.success('Saved.');
    },
    onError: (e) => toast.error(e instanceof ApiError ? e.message : 'That did not work. Try again.'),
  });
  return (
    <Row
      stacked
      label="About you"
      hint={
        <>
          A few lines on <Link to={`/u/${user.username}`} className="text-accent-fg hover:underline">your profile</Link>. Who sees them is under Privacy.
        </>
      }
    >
      <form
        className="flex w-full max-w-[680px] flex-col items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          save.mutate();
        }}
      >
        <Textarea aria-label="About you" rows={4} value={about} maxLength={1000} onChange={(e) => setAbout(e.target.value)} placeholder="What you play, where to find you, anything you like." className="w-full" />
        <div className="flex items-center gap-3">
          <span className="tabular-nums text-caption text-fg-4">{about.length} / 1000</span>
          <Button type="submit" loading={save.isPending} disabled={about === user.about}>
            Save
          </Button>
        </div>
      </form>
    </Row>
  );
}

const AUDIENCES: [Audience, string][] = [
  ['everyone', 'Everyone'],
  ['friends', 'Friends only'],
  ['nobody', 'Only me'],
];

/** Who sees what on your profile, and who may reach you. Each choice is saved as it is made. */
function PrivacySettings({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const save = useMutation({
    mutationFn: (privacy: Privacy) => api.put<User>('/account/privacy', privacy),
    onSuccess: (u) => {
      queryClient.setQueryData(keys.me, u);
      void queryClient.invalidateQueries({ queryKey: ['profile'] });
      toast.success('Privacy saved.');
    },
    onError: (e) => toast.error(e instanceof ApiError ? e.message : 'That did not work. Try again.'),
  });
  const p = save.isPending && save.variables ? save.variables : user.privacy;
  const set = (change: Partial<Privacy>) => save.mutate({ ...user.privacy, ...change });
  const choose = (value: string, options: [string, string][], onChange: (v: string) => void, label: string) => (
    <select
      aria-label={label}
      value={value}
      disabled={save.isPending}
      onChange={(e) => onChange(e.target.value)}
      className="h-9 w-44 cursor-pointer rounded-md pointer-coarse:h-11 border border-line bg-fill-1 px-3 text-body text-fg hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none disabled:opacity-60"
    >
      {options.map(([v, l]) => (
        <option key={v} value={v}>
          {l}
        </option>
      ))}
    </select>
  );
  return (
    <Group title="Privacy" description="Your nickname and picture show wherever you do. People you block see none of this and can't reach you.">
      <Row label="About you" hint="What you wrote about yourself.">
        {choose(p.show_about, AUDIENCES, (v) => set({ show_about: v as Audience }), 'Who sees your about text')}
      </Row>
      <Row label="Servers" hint="The listed servers you run.">
        {choose(p.show_servers, AUDIENCES, (v) => set({ show_servers: v as Audience }), 'Who sees your servers')}
      </Row>
      <Row label="Assets" hint="The names of the assets you made. Their files are never shown.">
        {choose(p.show_assets, AUDIENCES, (v) => set({ show_assets: v as Audience }), 'Who sees your assets')}
      </Row>
      <Row label="Friend requests" hint="Who can ask to be your friend.">
        {choose(
          p.friend_requests,
          [
            ['everyone', 'Everyone'],
            ['nobody', 'No one'],
          ],
          (v) => set({ friend_requests: v as Privacy['friend_requests'] }),
          'Who can send you friend requests',
        )}
      </Row>
      <Row label="Messages" hint="Who can message you and add you to groups.">
        {choose(
          p.messages,
          [
            ['friends', 'Friends'],
            ['nobody', 'No one'],
          ],
          (v) => set({ messages: v as Privacy['messages'] }),
          'Who can message you',
        )}
      </Row>
    </Group>
  );
}

/** One field switched on or off for one server. */
interface ShareChange {
  server: ProfileShares;
  field: ProfileField;
  on: boolean;
}

/**
 * Game servers that asked for your profile in the game: a switch per field, and an undo for
 * "Don't ask again". Each switch is saved as it is flipped; sharing your email asks first.
 */
function ServerShares({ user }: { user: User }) {
  const queryClient = useQueryClient();
  const shares = useProfileShares();
  const [email, setEmail] = useState<ShareChange | null>(null);
  const set = useMutation({
    mutationFn: ({ server, field, on }: ShareChange) =>
      api.put<ProfileShares>(`/account/profile-shares/${server.server_id}`, { field, decision: on ? 'shared' : 'refused' }),
    onSuccess: (saved) => {
      queryClient.setQueryData<ProfileShares[]>(keys.profileShares, (list) => list?.map((s) => (s.server_id === saved.server_id ? saved : s)));
      setEmail(null);
    },
    onError: (e) => toast.error(e instanceof ApiError ? e.message : 'That did not work. Try again.'),
  });
  const askAgain = useMutation({
    mutationFn: (server: ProfileShares) => api.post(`/account/profile-shares/${server.server_id}/ask-again`),
    onSuccess: (_, server) => {
      void queryClient.invalidateQueries({ queryKey: keys.profileShares });
      toast.success(`${server.name} may ask again the next time you play there.`);
    },
    onError: (e) => toast.error(e instanceof ApiError ? e.message : 'That did not work. Try again.'),
  });
  const flip = (change: ShareChange) => (change.field === 'email' && change.on ? setEmail(change) : set.mutate(change));
  const confirmed = !!user.email_verified_at;
  const list = shares.data;
  return (
    <Group
      title="Servers you share with"
      description="Game servers that asked for your profile while you played. A field switched on is sent to that server whenever its scripts ask; switching it off stops that. Data a server already received can't be taken back: ask its owner to delete it."
    >
      {list?.length === 0 && <Row label="None yet" hint="When a server asks for your profile in the game, your answer shows here." />}
      {list?.map((server) => {
        const never = PROFILE_FIELDS.some(([f]) => server.fields[f] === 'never');
        return (
          <Row
            key={server.server_id}
            stacked
            label={server.name}
            hint={
              <>
                {shareSummary(server.fields)} <span className="tabular-nums">Changed {ago(server.updated_at)}.</span>
              </>
            }
          >
            <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
              {PROFILE_FIELDS.map(([field, label]) => {
                const pending = set.isPending && set.variables.server.server_id === server.server_id && set.variables.field === field;
                const on = pending ? set.variables.on : server.fields[field] === 'shared';
                // An unconfirmed email is never sent, so it can't be switched on; it can be switched off.
                const locked = field === 'email' && !confirmed && !on;
                return (
                  <span key={field} className="flex items-center gap-2 text-body text-fg-2">
                    <Switch
                      checked={on}
                      disabled={pending || locked}
                      label={`Share your ${label.toLowerCase()} with ${server.name}`}
                      onCheckedChange={(v) => flip({ server, field, on: v })}
                    />
                    {label}
                    {server.fields[field] === 'never' && <Badge>Won't ask</Badge>}
                  </span>
                );
              })}
            </div>
            {(never || !confirmed) && (
              <div className="flex flex-wrap items-center justify-between gap-3">
                <span className="text-secondary text-fg-3">
                  {!confirmed && 'Your email is shared only once it is confirmed. '}
                  {never && 'You chose "Don\'t ask again" for some fields.'}
                </span>
                {never && (
                  <Button size="sm" variant="ghost" loading={askAgain.isPending && askAgain.variables.server_id === server.server_id} onClick={() => askAgain.mutate(server)}>
                    Let it ask again
                  </Button>
                )}
              </div>
            )}
          </Row>
        );
      })}
      <Confirm
        open={!!email}
        onOpenChange={(open) => !open && setEmail(null)}
        title={`Share your email with ${email?.server.name ?? 'this server'}?`}
        description={`Its owner gets ${user.email ?? 'your email address'} and may contact you or keep it. Switching it off later stops new answers, but can't take back what the server already received.`}
        confirmLabel="Share email"
        destructive={false}
        loading={set.isPending}
        onConfirm={() => email && set.mutate(email)}
      />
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
      <Row stacked label={user.has_password ? 'Change password' : 'Set a password'} hint={user.has_password ? 'Changing it signs you out everywhere else.' : 'Set one to sign in.'}>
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
    <Group title="Benchmark" description="Play sessions the launcher sent when you finished playing (Settings › Privacy › Share play sessions turns it off). They count, without your name, in the published numbers.">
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
      <Row label="Delete account" hint="Deletes your servers, assets, tickets, sessions and gameplay telemetry. Cannot be undone.">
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

function SignOut() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const logout = useMutation({
    mutationFn: () => api.post('/auth/logout'),
    onSuccess: () => {
      queryClient.clear();
      navigate('/login');
    },
  });
  return (
    <Button variant="secondary" loading={logout.isPending} onClick={() => logout.mutate()}>
      <LogOut /> Sign out
    </Button>
  );
}

/** Your profile: what people see of you, and who sees what. */
export function ProfileSettingsPage() {
  useTitle('Profile');
  const { data: user } = useMe();

  if (!user) return null;
  return (
    <>
      <PageHeader
        title="Profile"
        description="What other players see of you, and who sees what."
        action={
          <Link to={`/u/${user.username}`} className="pressable inline-flex h-9 pointer-coarse:h-11 items-center rounded-md px-4 text-body font-medium text-fg-2 glass-thin hover:text-fg">
            View your profile
          </Link>
        }
      />
      <FlatGroups>
        <Profile user={user} />
        <PrivacySettings user={user} />
        <ServerShares user={user} />
      </FlatGroups>
    </>
  );
}

export function AccountPage() {
  useTitle('Account');
  const { data: user } = useMe();

  if (!user) return null;
  return (
    <>
      <PageHeader title="Account" description={`Signed in as @${user.username}.`} action={<SignOut />} />
      <FlatGroups>
        <Email user={user} />
        <Password user={user} />
        <Sessions />
        <Launchers />
        <BenchSessions />
        <DeleteAccount user={user} />
      </FlatGroups>
    </>
  );
}
