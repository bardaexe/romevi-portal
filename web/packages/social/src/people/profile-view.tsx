// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Box, Ellipsis, EyeOff, Flag, ShieldBan, ShieldCheck, UserMinus, Users } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { Avatar } from '../ui/avatar';
import { LiveDot } from '../ui/badge';
import { Button } from '../ui/button';
import { Card } from '../ui/card';
import { Confirm } from '../ui/dialog';
import { Empty } from '../ui/empty';
import { Menu, MenuItem, MenuSeparator } from '../ui/menu';
import { ServerIcon } from '../ui/server-icon';
import { Skeleton } from '../ui/skeleton';
import { date } from '../lib/format';
import type { Profile } from '../api';
import { PlaceLink, useSocial } from '../host';
import { useProfile } from '../queries';
import { ReportDialog } from '../reports/report-dialog';
import { useText } from '../text';
import { ProfileButtons, useProfileActions } from './profile-actions';

/*
 * Someone's profile: their picture and name across the top with what you can do about them, then
 * what they wrote about themselves, the servers they run and the assets they made. A part they
 * keep from you says so instead of showing nothing.
 */

/** What only the host knows of a profile. */
interface ProfileParts {
  /** On your own profile: the way to change it, where the host has one. */
  edit?: ReactNode;
  /** A server's country as its flag. */
  flag?: (region: string) => ReactNode;
  /** Show the assets they made (hosted assets are for developers, for now). */
  assets?: boolean;
}

/** A profile, by id or username. `onLoaded` hears it, for the page's title. */
export function ProfileView({ user, onLoaded, ...more }: { user: string; onLoaded?: (profile: Profile | undefined) => void } & ProfileParts) {
  const text = useText();
  const { data: profile, isPending, isError } = useProfile(user);
  useEffect(() => onLoaded?.(profile), [onLoaded, profile]);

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
        <Empty icon={Users} title={text('profile.missing')}>
          {text('profile.missingText')}
        </Empty>
      </div>
    );
  }
  return <View profile={profile} more={more} />;
}

function View({ profile, more }: { profile: Profile; more: ProfileParts }) {
  const text = useText();
  const { locale } = useSocial();
  const relation = profile.relation;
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
              {profile.staff && <ShieldCheck className="size-6 shrink-0 text-accent-fg" aria-label={text('people.staff')} />}
            </h1>
            <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-secondary text-fg-3">
              <bdi>@{profile.username}</bdi>
              <span>{text('people.joined', { date: date(profile.joined, locale) })}</span>
              {profile.staff && <span className="text-accent-fg">{text('people.staff')}</span>}
            </div>
          </div>
        </div>
        {relation && !relation.me && (
          <div className="flex shrink-0 items-center gap-2">
            {relation.blocked ? (
              <Button variant="secondary" loading={block.isPending} onClick={() => block.mutate(false)}>
                {text('friends.unblock')}
              </Button>
            ) : (
              <ProfileButtons profile={profile} />
            )}
            <Menu
              align="end"
              trigger={
                <Button variant="ghost" size="icon" aria-label={text('profile.more', { name: profile.nickname })}>
                  <Ellipsis />
                </Button>
              }
            >
              {relation.friend === 'friends' && (
                <MenuItem onClick={() => setConfirm('remove')}>
                  <UserMinus className="size-4 text-fg-3" /> {text('friends.remove')}
                </MenuItem>
              )}
              {relation.friend === 'outgoing' && (
                <MenuItem onClick={() => remove.mutate()}>
                  <UserMinus className="size-4 text-fg-3" /> {text('profile.cancelRequest')}
                </MenuItem>
              )}
              {!relation.blocked && (
                <MenuItem onClick={() => setConfirm('block')}>
                  <ShieldBan className="size-4 text-fg-3" /> {text('friends.block')}
                </MenuItem>
              )}
              <MenuSeparator />
              <MenuItem danger onClick={() => setReporting(true)}>
                <Flag className="size-4" /> {text('friends.report')}
              </MenuItem>
            </Menu>
          </div>
        )}
        {relation?.me && more.edit}
      </div>

      <div className="mt-10 grid grid-cols-1 gap-6 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
        <Section title={text('profile.about')} className="xl:col-span-2">
          {profile.about === null ? (
            <Hidden>{text('profile.aboutPrivate', { name: profile.nickname })}</Hidden>
          ) : profile.about ? (
            <p className="max-w-[75ch] text-body whitespace-pre-line break-words text-fg-2">{profile.about}</p>
          ) : (
            <p className="text-body text-fg-4">{relation?.me ? text('profile.aboutYoursEmpty') : text('profile.aboutEmpty')}</p>
          )}
        </Section>

        <Section title={text('profile.servers')} count={profile.servers?.length}>
          <ProfileServers profile={profile} flag={more.flag} />
        </Section>

        {more.assets && (
          <Section title={text('profile.assets')} count={profile.assets?.length}>
            <ProfileAssets profile={profile} />
          </Section>
        )}
      </div>

      <Confirm
        open={confirm === 'remove'}
        onOpenChange={(isOpen) => !isOpen && setConfirm(null)}
        title={text('friends.removeTitle', { name: profile.nickname })}
        description={text('profile.removeText')}
        confirmLabel={text('friends.remove')}
        loading={remove.isPending}
        onConfirm={() => remove.mutate(undefined, { onSuccess: () => setConfirm(null) })}
      />
      <Confirm
        open={confirm === 'block'}
        onOpenChange={(isOpen) => !isOpen && setConfirm(null)}
        title={text('friends.blockTitle', { name: profile.nickname })}
        description={text('profile.blockText')}
        confirmLabel={text('friends.block')}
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

/** A part they keep from you. */
function Hidden({ children }: { children: ReactNode }) {
  return (
    <p className="flex items-center gap-2 text-body text-fg-4">
      <EyeOff className="size-4 shrink-0" aria-hidden />
      {children}
    </p>
  );
}

/** Their listed servers, each a link to its page; or that they keep them private. */
function ProfileServers({ profile, flag }: { profile: Profile; flag?: ProfileParts['flag'] }) {
  const text = useText();
  return profile.servers === null ? (
    <Hidden>{text('profile.serversPrivate', { name: profile.nickname })}</Hidden>
  ) : profile.servers.length === 0 ? (
    <p className="text-body text-fg-4">{text('profile.serversEmpty')}</p>
  ) : (
    <ul className="-mx-2 flex flex-col">
      {profile.servers.map((server) => (
        <li key={server.id}>
          <PlaceLink place={{ kind: 'server', id: server.id }} className="flex items-center gap-3 rounded-lg px-2 py-2.5 hover:bg-fill-1">
            <ServerIcon name={server.name} url={server.icon_url} />
            <span className="min-w-0 flex-1">
              <span className="flex items-center gap-2">
                <span className="truncate font-medium text-fg">{server.name}</span>
                {server.region && flag?.(server.region)}
              </span>
              {server.description && <span className="block truncate text-secondary text-fg-3">{server.description}</span>}
            </span>
            <span className="tabular-nums inline-flex shrink-0 items-center gap-1.5 text-secondary text-fg-3">
              <LiveDot live={server.online} />
              {server.online ? `${server.players ?? 0} / ${server.max_players ?? 0}` : text('profile.offline')}
            </span>
          </PlaceLink>
        </li>
      ))}
    </ul>
  );
}

/** Their assets; or that they keep them private. */
function ProfileAssets({ profile }: { profile: Profile }) {
  const text = useText();
  const { locale } = useSocial();
  return profile.assets === null ? (
    <Hidden>{text('profile.assetsPrivate', { name: profile.nickname })}</Hidden>
  ) : profile.assets.length === 0 ? (
    <p className="text-body text-fg-4">{text('profile.assetsEmpty')}</p>
  ) : (
    <ul className="flex flex-col divide-y divide-line">
      {profile.assets.map((asset) => (
        <li key={asset.id} className="flex items-center gap-3 py-2.5">
          <span className="grid size-9 shrink-0 place-items-center rounded-md bg-fill-2 text-fg-3">
            <Box className="size-4" />
          </span>
          <span className="min-w-0 flex-1">
            <span className="block truncate font-mono text-secondary text-fg">{asset.name}</span>
            {asset.description && <span className="block truncate text-secondary text-fg-3">{asset.description}</span>}
          </span>
          <span className="shrink-0 text-caption text-fg-4">{text('profile.updated', { date: date(asset.updated_at, locale) })}</span>
        </li>
      ))}
    </ul>
  );
}
