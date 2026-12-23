// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { classNames } from '@/lib/class-names';
import { Logo } from '@romevi/social/ui/logo';

export { Logo };

/** "ROME VI" set as the launcher sets its name: the name heavy, then "Portal" in pink script. */
export function Wordmark({ size = 'md' }: { size?: 'md' | 'lg' }) {
  const large = size === 'lg';
  return (
    <span className={classNames('flex items-center', large ? 'gap-3' : 'gap-2.5')}>
      <Logo className={large ? 'h-11 w-auto' : 'h-8 w-auto'} />
      <span className="flex items-baseline leading-none">
        <span className={classNames('font-display font-extrabold tracking-[-0.02em] text-fg', large ? 'text-[24px]' : 'text-[19px]')}>ROME VI</span>
        <span className={classNames('ml-1 font-script text-accent-fg', large ? 'text-[28px]' : 'text-[22px]')}>Portal</span>
      </span>
    </span>
  );
}
