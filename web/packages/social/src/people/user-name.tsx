// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { PreviewCard } from '@base-ui/react/preview-card';
import { ShieldCheck } from 'lucide-react';
import { useRef, useState, type ReactNode } from 'react';
import { Avatar } from '../ui/avatar';
import { Spinner } from '../ui/spinner';
import { classNames } from '../lib/class-names';
import { date } from '../lib/format';
import { PlaceLink, useSocial } from '../host';
import { useProfile } from '../queries';
import { useText } from '../text';
import { ProfileButtons } from './profile-actions';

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
    const start = point.current;
    if (!start) return trigger.current;
    return { getBoundingClientRect: () => DOMRect.fromRect({ x: start.x, y: start.y, width: 0, height: 0 }) };
  };
  return (
    <PreviewCard.Root open={open} onOpenChange={setOpen}>
      <PreviewCard.Trigger
        ref={trigger}
        delay={450}
        closeDelay={150}
        render={<PlaceLink place={{ kind: 'profile', user }} />}
        onPointerEnter={(e) => {
          if (!open) point.current = { x: e.clientX, y: e.clientY };
        }}
        onPointerMove={(e) => {
          if (!open) point.current = { x: e.clientX, y: e.clientY };
        }}
        onFocus={() => {
          point.current = null;
        }}
        className={classNames('rounded-[3px] font-medium text-inherit hover:text-fg hover:underline hover:underline-offset-2', className)}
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
  const text = useText();
  const { locale } = useSocial();
  const { data: profile, isPending, isError } = useProfile(user);
  if (isPending) {
    return (
      <div className="grid h-28 place-items-center text-accent">
        <Spinner className="size-4" />
      </div>
    );
  }
  if (isError || !profile) return <p className="p-4 text-secondary text-fg-3">{text('people.failed')}</p>;
  return (
    <div className="p-4">
      <div className="flex items-center gap-3">
        <Avatar name={profile.nickname} url={profile.avatar_url} className="size-14 rounded-lg text-section" />
        <div className="min-w-0">
          <PlaceLink place={{ kind: 'profile', user: profile.username }} className="flex items-center gap-1.5 hover:underline">
            <span className="truncate font-display text-lead font-semibold text-fg">{profile.nickname}</span>
            {profile.staff && <ShieldCheck className="size-4 shrink-0 text-accent-fg" aria-label={text('people.staff')} />}
          </PlaceLink>
          <div className="truncate text-secondary text-fg-3"><bdi>@{profile.username}</bdi></div>
          <div className="text-caption text-fg-4">{text('people.joined', { date: date(profile.joined, locale) })}</div>
        </div>
      </div>
      {profile.about && <p className="mt-3 line-clamp-3 text-secondary whitespace-pre-line break-words text-fg-2">{profile.about}</p>}
      <div className="mt-4 flex flex-wrap gap-2 [&>*]:flex-1">
        <ProfileButtons profile={profile} size="sm" />
        <PlaceLink
          place={{ kind: 'profile', user: profile.username }}
          className="pressable inline-flex h-8 shrink-0 items-center justify-center rounded-md px-3 text-secondary font-medium text-fg-2 hover:bg-fill-2 hover:text-fg"
        >
          {text('friends.viewProfile')}
        </PlaceLink>
      </div>
    </div>
  );
}
