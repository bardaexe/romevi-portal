// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { cva, type VariantProps } from 'class-variance-authority';
import type { HTMLAttributes } from 'react';
import { classNames } from '../lib/class-names';

/** A small outlined tag, as the launcher's row tags: a rectangle with a 1 px border, never a pill. */
const badge = cva('inline-flex h-5 items-center gap-1.5 rounded-[4px] border px-1.5 text-[11px] leading-none font-semibold whitespace-nowrap', {
  variants: {
    tone: {
      neutral: 'border-line-2 text-fg-3',
      accent: 'border-accent/40 text-accent-fg',
      ok: 'border-ok/40 text-ok',
      warn: 'border-warn/45 text-warn',
      danger: 'border-bad/45 text-bad',
    },
  },
  defaultVariants: { tone: 'neutral' },
});

export function Badge({ className, tone, ...props }: HTMLAttributes<HTMLSpanElement> & VariantProps<typeof badge>) {
  return <span className={classNames(badge({ tone }), className)} {...props} />;
}

/** A plain status dot: no glow, no pulse. */
export function LiveDot({ live }: { live: boolean }) {
  return <span aria-hidden className={classNames('inline-block size-2 shrink-0 rounded-full', live ? 'bg-ok' : 'bg-fg-4')} />;
}
