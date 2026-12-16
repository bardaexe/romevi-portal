// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { classNames } from '@/lib/class-names';
import { countryName, flagUrl } from '@/lib/regions';

/**
 * A server's country: its flag, then its name. The flag is decoration (the name says it), loaded
 * lazily and only when shown. Nothing at all for a server that names no country.
 */
export function Country({ code, className, nameless }: { code: string; className?: string; nameless?: boolean }) {
  const name = countryName(code);
  if (!name) return null;
  const flag = flagUrl(code);
  return (
    <span className={classNames('inline-flex min-w-0 items-center gap-1.5', className)} title={nameless ? name : undefined}>
      {flag && (
        <img
          src={flag}
          alt=""
          width={16}
          height={11}
          loading="lazy"
          decoding="async"
          draggable={false}
          className="h-[11px] w-4 shrink-0 rounded-[2px] object-cover outline -outline-offset-1 outline-white/12"
        />
      )}
      {nameless ? <span className="sr-only">{name}</span> : <span className="truncate">{name}</span>}
    </span>
  );
}
