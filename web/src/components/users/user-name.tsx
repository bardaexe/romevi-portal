// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { PreviewCard } from '@base-ui/react/preview-card';
import { ShieldCheck } from 'lucide-react';
import { useRef, useState, type ReactNode } from 'react';
import { Link } from 'react-router';
import { ProfileButtons } from '@/components/users/profile-actions';
import { Avatar } from '@/components/ui/avatar';
import { Spinner } from '@/components/ui/spinner';
import { cn } from '@/lib/cn';
import { date } from '@/lib/format';
import { useProfile } from '@/lib/queries';

/** A profile's address in the portal. */
export function profilePath(key: string) {
  return `/u/${encodeURIComponent(key)}`;
}

/**
 * A person's name that leads to their profile. Resting the pointer on it shows a small card about
 * them where the pointer is: their picture, name, a few lines about them and what you can do.
 * `user` is their id (or username).
 */
export function UserName({ user, children, className }: { user: string; children: ReactNode; className?: string }) {
  const [open, setOpen] = useState(false);
  // Where the pointer came in: the card opens there and stays put while it is open.
  const point = useRef<{ x: number; y: number } | null>(null);
  const trigger = useRef<HTMLAnchorElement>(null);
  const anchor = () => {
    const p = point.current;
    if (!p) return trigger.current;
    return { getBoundingClientRect: () => DOMRect.fromRect({ x: p.x, y: p.y, width: 0, height: 0 }) };
  };
  return (
    <PreviewCard.Root open={open} onOpenChange={setOpen}>
      <PreviewCard.Trigger
        ref={trigger}
        delay={450}
        closeDelay={150}
        render={<Link to={profilePath(user)} />}
        onPointerEnter={(e) => {
          if (!open) point.current = { x: e.clientX, y: e.clientY };
        }}
        onPointerMove={(e) => {
          if (!open) point.current = { x: e.clientX, y: e.clientY };
        }}
        onFocus={() => {
          point.current = null;
        }}
        className={cn('rounded-[3px] font-medium text-inherit hover:text-fg hover:underline hover:underline-offset-2', className)}
      >
        {children}
      </PreviewCard.Trigger>
      <PreviewCard.Portal>
        <PreviewCard.Positioner anchor={anchor} side="bottom" align="start" sideOffset={14} collisionPadding={12} className="z-50 outline-none">
          <PreviewCard.Popup className="popup-motion w-[300px] rounded-xl border border-line bg-raised/95 shadow-[var(--shadow-float)] backdrop-blur-xl outline-none">
            {open && <Card user={user} />}
          </PreviewCard.Popup>
        </PreviewCard.Positioner>
      </PreviewCard.Portal>
    </PreviewCard.Root>
  );
}

function Card({ user }: { user: string }) {
  const { data: profile, isPending, isError } = useProfile(user);
  if (isPending) {
    return (
      <div className="grid h-28 place-items-center text-accent">
        <Spinner className="size-4" />
      </div>
    );
  }
  if (isError || !profile) return <p className="p-4 text-secondary text-fg-3">This profile could not be loaded.</p>;
  return (
    <div className="p-4">
      <div className="flex items-center gap-3">
        <Avatar name={profile.nickname} url={profile.avatar_url} className="size-14 rounded-lg text-section" />
        <div className="min-w-0">
          <Link to={profilePath(profile.username)} className="flex items-center gap-1.5 hover:underline">
            <span className="truncate font-display text-lead font-semibold text-fg">{profile.nickname}</span>
            {profile.staff && <ShieldCheck className="size-4 shrink-0 text-accent-fg" aria-label="ROME VI staff" />}
          </Link>
          <div className="truncate text-secondary text-fg-3">@{profile.username}</div>
          <div className="text-caption text-fg-4">Joined {date(profile.joined)}</div>
        </div>
      </div>
      {profile.about && <p className="mt-3 line-clamp-3 text-secondary whitespace-pre-line break-words text-fg-2">{profile.about}</p>}
      <div className="mt-4 flex flex-wrap gap-2 [&>*]:flex-1">
        <ProfileButtons profile={profile} size="sm" />
        <Link
          to={profilePath(profile.username)}
          className="pressable inline-flex h-8 shrink-0 items-center justify-center rounded-md px-3 text-secondary font-medium text-fg-2 hover:bg-fill-2 hover:text-fg"
        >
          View profile
        </Link>
      </div>
    </div>
  );
}
