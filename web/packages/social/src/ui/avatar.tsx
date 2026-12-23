// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { classNames } from '../lib/class-names';

/** Everyone without a picture of their own: the host serves it (the portal and the launcher both do). */
export const DEFAULT_AVATAR = '/default-avatar.jpg';

/** A person's profile picture, or the ROME VI default when they have none. */
export function Avatar({ name, url, className }: { name: string; url: string | null; className?: string }) {
  const [broken, setBroken] = useState<string | null>(null);
  const shown = url && broken !== url ? url : DEFAULT_AVATAR;
  return (
    <span
      className={classNames(
        'grid size-8 shrink-0 place-items-center overflow-hidden rounded-md bg-fill-3 font-display text-body font-bold text-fg',
        className,
      )}
    >
      {broken === DEFAULT_AVATAR ? (
        <span aria-hidden>{name.slice(0, 1).toUpperCase()}</span>
      ) : (
        <img
          src={shown}
          alt=""
          width={64}
          height={64}
          loading="lazy"
          decoding="async"
          className="size-full object-cover"
          draggable={false}
          onError={() => setBroken(shown)}
        />
      )}
    </span>
  );
}
