// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Box, Ellipsis, EyeOff, Flag, ShieldBan, ShieldCheck, UserMinus, Users } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { Link, useParams } from 'react-router';
import { ReportDialog } from '@/components/report-dialog';
import { ProfileButtons, useProfileActions } from '@/components/users/profile-actions';
import { Avatar } from '@/components/ui/avatar';
import { LiveDot } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Country } from '@/components/ui/country';
import { Confirm } from '@/components/ui/dialog';
import { Empty } from '@/components/ui/empty';
import { Menu, MenuItem, MenuSeparator } from '@/components/ui/menu';
import { ServerIcon } from '@/components/ui/picture';
import { Skeleton } from '@/components/ui/skeleton';
import { date } from '@/lib/format';
import { useProfile } from '@/lib/queries';
import type { Profile } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

/*
 * Someone's profile: their picture and name across the top with what you can do about them, then
 * what they wrote about themselves, the servers they run and the assets they made. A part they
 * keep from you says so instead of showing nothing.
 */

export function ProfilePage() {
  const { key = '' } = useParams();
  const { data: profile, isPending, isError } = useProfile(key);
  useTitle(profile ? `${profile.nickname} (@${profile.username})` : 'Profile');

  if (isPending) {
    return (
      <div className="pt-10">
        <div className="flex items-center gap-5">
          <Skeleton className="size-24 rounded-2xl" />
          <div className="flex flex-col gap-2">
            <Skeleton className="h-7 w-48" />
            <Skeleton className="h-4 w-32" />
          </div>
        </div>
        <Skeleton className="mt-10 h-32 w-full rounded-xl" />
      </div>
    );
  }
  if (isError || !profile) {
    return (
      <div className="pt-16">
        <Empty icon={Users} title="No one here">
          This player does not exist, or their account is closed.
        </Empty>
      </div>
    );
  }
  return <View profile={profile} />;
}

function View({ profile }: { profile: Profile }) {
  const r = profile.relation;
  const { remove, block } = useProfileActions(profile);
  const [confirm, setConfirm] = useState<'remove' | 'block' | null>(null);
  const [reporting, setReporting] = useState(false);

  return (
    <div className="pt-10">
      <div className="flex flex-col gap-6 sm:flex-row sm:items-end sm:justify-between">
        <div className="flex min-w-0 items-center gap-5">
          <Avatar name={profile.nickname} url={profile.avatar_url} className="size-24 rounded-2xl text-title" />
          <div className="min-w-0">
            <h1 className="flex items-center gap-2 font-display text-title font-semibold tracking-[-0.02em] break-words text-fg">
              {profile.nickname}
              {profile.staff && <ShieldCheck className="size-6 shrink-0 text-accent-fg" aria-label="ROME VI staff" />}
            </h1>
            <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-secondary text-fg-3">
              <span>@{profile.username}</span>
              <span>Joined {date(profile.joined)}</span>
              {profile.staff && <span className="text-accent-fg">ROME VI staff</span>}
            </div>
          </div>
        </div>
        {r && !r.me && (
          <div className="flex shrink-0 items-center gap-2">
            {r.blocked ? (
              <Button variant="secondary" loading={block.isPending} onClick={() => block.mutate(false)}>
                Unblock
              </Button>
            ) : (
              <ProfileButtons profile={profile} />
            )}
            <Menu
              align="end"
              trigger={
                <Button variant="ghost" size="icon" aria-label={`More for ${profile.nickname}`}>
                  <Ellipsis />
                </Button>
              }
            >
              {r.friend === 'friends' && (
                <MenuItem onClick={() => setConfirm('remove')}>
                  <UserMinus className="size-4 text-fg-3" /> Remove friend
                </MenuItem>
              )}
              {r.friend === 'outgoing' && (
                <MenuItem onClick={() => remove.mutate()}>
                  <UserMinus className="size-4 text-fg-3" /> Cancel request
                </MenuItem>
              )}
              {!r.blocked && (
                <MenuItem onClick={() => setConfirm('block')}>
                  <ShieldBan className="size-4 text-fg-3" /> Block
                </MenuItem>
              )}
              <MenuSeparator />
              <MenuItem danger onClick={() => setReporting(true)}>
                <Flag className="size-4" /> Report
              </MenuItem>
            </Menu>
          </div>
        )}
        {r?.me && (
          <Link to="/account" className="pressable inline-flex h-9 pointer-coarse:h-11 items-center rounded-md px-4 text-body font-medium text-fg-2 glass-thin hover:text-fg">
            Edit profile and privacy
          </Link>
        )}
      </div>

      <div className="mt-10 grid grid-cols-1 gap-6 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <Section title="About" className="xl:col-span-2">
          {profile.about === null ? (
            <Hidden profile={profile} what="what they wrote about themselves" />
          ) : profile.about ? (
            <p className="max-w-[75ch] text-body whitespace-pre-line break-words text-fg-2">{profile.about}</p>
          ) : (
            <p className="text-body text-fg-4">{r?.me ? 'You have not written anything about yourself yet.' : 'Nothing written yet.'}</p>
          )}
        </Section>

        <Section title="Servers" count={profile.servers?.length}>
          {profile.servers === null ? (
            <Hidden profile={profile} what="their servers" />
          ) : profile.servers.length === 0 ? (
            <p className="text-body text-fg-4">No listed servers.</p>
          ) : (
            <ul className="-mx-2 flex flex-col">
              {profile.servers.map((s) => (
                <li key={s.id}>
                  <Link to={`/browse/${s.id}`} className="flex items-center gap-3 rounded-lg px-2 py-2.5 hover:bg-fill-1">
                    <ServerIcon name={s.name} url={s.icon_url} />
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-2">
                        <span className="truncate font-medium text-fg">{s.name}</span>
                        {s.region && <Country code={s.region} nameless className="shrink-0" />}
                      </span>
                      {s.description && <span className="block truncate text-secondary text-fg-3">{s.description}</span>}
                    </span>
                    <span className="tabular-nums inline-flex shrink-0 items-center gap-1.5 text-secondary text-fg-3">
                      <LiveDot live={s.online} />
                      {s.online ? `${s.players ?? 0} / ${s.max_players ?? 0}` : 'Offline'}
                    </span>
                  </Link>
                </li>
              ))}
            </ul>
          )}
        </Section>

        <Section title="Assets" count={profile.assets?.length}>
          {profile.assets === null ? (
            <Hidden profile={profile} what="their assets" />
          ) : profile.assets.length === 0 ? (
            <p className="text-body text-fg-4">No assets yet.</p>
          ) : (
            <ul className="flex flex-col divide-y divide-line">
              {profile.assets.map((a) => (
                <li key={a.id} className="flex items-center gap-3 py-2.5">
                  <span className="grid size-9 shrink-0 place-items-center rounded-md bg-fill-2 text-fg-3">
                    <Box className="size-4" />
                  </span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate font-mono text-secondary text-fg">{a.name}</span>
                    {a.description && <span className="block truncate text-secondary text-fg-3">{a.description}</span>}
                  </span>
                  <span className="shrink-0 text-caption text-fg-4">Updated {date(a.updated_at)}</span>
                </li>
              ))}
            </ul>
          )}
        </Section>
      </div>

      <Confirm
        open={confirm === 'remove'}
        onOpenChange={(o) => !o && setConfirm(null)}
        title={`Remove ${profile.nickname}?`}
        description="You stop seeing where each other plays and can no longer message each other. Either of you can send a new request later."
        confirmLabel="Remove friend"
        loading={remove.isPending}
        onConfirm={() => remove.mutate(undefined, { onSuccess: () => setConfirm(null) })}
      />
      <Confirm
        open={confirm === 'block'}
        onOpenChange={(o) => !o && setConfirm(null)}
        title={`Block ${profile.nickname}?`}
        description="You stop being friends; neither of you can send the other a request or a message, and they see nothing on your profile. They are not told."
        confirmLabel="Block"
        loading={block.isPending}
        onConfirm={() => block.mutate(true, { onSuccess: () => setConfirm(null) })}
      />
      <ReportDialog target={reporting ? { kind: 'player', id: profile.id, name: profile.nickname } : null} onClose={() => setReporting(false)} />
    </div>
  );
}

function Section({ title, count, children, className }: { title: string; count?: number; children: ReactNode; className?: string }) {
  return (
    <Card className={className}>
      <h2 className="flex items-baseline gap-2 border-b border-line px-5 py-4 text-lead font-semibold text-fg">
        {title}
        {count !== undefined && count > 0 && <span className="tabular-nums text-secondary font-normal text-fg-4">{count}</span>}
      </h2>
      <div className="px-5 py-4">{children}</div>
    </Card>
  );
}

function Hidden({ profile, what }: { profile: Profile; what: string }) {
  return (
    <p className="flex items-center gap-2 text-body text-fg-4">
      <EyeOff className="size-4 shrink-0" aria-hidden />
      {profile.nickname} keeps {what} private.
    </p>
  );
}
