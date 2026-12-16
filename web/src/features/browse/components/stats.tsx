// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowUpRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { classNames } from '@/lib/class-names';
import { webLink } from '@/lib/regions';

/** One figure on the server's page, under its label. */
export function Stat({ label, children, wide }: { label: string; children: ReactNode; wide?: boolean }) {
  return (
    <div className={classNames('min-w-0', wide && 'col-span-2')}>
      <dt className="text-caption text-fg-3">{label}</dt>
      <dd className="tabular-nums mt-1 truncate text-body text-fg">{children}</dd>
    </div>
  );
}

/** A web address becomes a link that leaves the portal; anything else stays text. */
/** A detail the owner gave: a web address shows as a link, anything else as text. */
export function DetailValue({ value }: { value: string }) {
  const href = webLink(value);
  if (!href) return <>{value}</>;
  return (
    <a href={href} target="_blank" rel="noopener noreferrer nofollow ugc" className="inline-flex max-w-full items-center gap-1 text-accent-fg hover:underline">
      <span className="truncate">{value}</span>
      <ArrowUpRight className="size-3.5 shrink-0" aria-hidden />
    </a>
  );
}
