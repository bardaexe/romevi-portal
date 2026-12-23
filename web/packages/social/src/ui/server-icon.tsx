// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { classNames } from '../lib/class-names';

const ICON_SIZES = {
  /** Inline, beside text (a friend's server). */
  xs: 'size-3.5 rounded-[3px] text-[8px]',
  /** A row of the server list. */
  md: 'size-10 rounded-lg text-body',
  /** The server's page. */
  xl: 'size-20 rounded-xl text-[28px] sm:size-24',
} as const;

/**
 * A server's icon, or its initial on a tile. Lazy: in the server list only the rows on screen
 * load theirs. No fade: the list is seen often and should feel instant.
 */
export function ServerIcon({ name, url, size = 'md', className }: { name: string; url: string | null; size?: keyof typeof ICON_SIZES; className?: string }) {
  const [broken, setBroken] = useState<string | null>(null);
  const shown = url && broken !== url;
  return (
    <span
      className={classNames(
        'grid shrink-0 place-items-center overflow-hidden bg-fill-3 font-display font-bold text-fg-2 outline -outline-offset-1 outline-white/8',
        ICON_SIZES[size],
        className,
      )}
    >
      {shown ? (
        <img src={url} alt="" width={96} height={96} loading="lazy" decoding="async" draggable={false} className="size-full object-cover" onError={() => setBroken(url)} />
      ) : (
        <span aria-hidden>{(name.trim()[0] ?? '?').toUpperCase()}</span>
      )}
    </span>
  );
}
