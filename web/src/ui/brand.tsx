// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { cn } from '@/lib/cn';

/** The ROME VI mark (assets/colorful_no_bg.png, with room for its glow). Size it by height. */
export function Logo({ className = 'h-8 w-auto' }: { className?: string }) {
  return <img src="/logo.png" alt="" draggable={false} className={cn('select-none', className)} />;
}

/** "ROME VI" set as the launcher sets its name: the name heavy, then "Portal" in pink script. */
export function Wordmark({ size = 'md' }: { size?: 'md' | 'lg' }) {
  const lg = size === 'lg';
  return (
    <span className={cn('flex items-center', lg ? 'gap-3' : 'gap-2.5')}>
      <Logo className={lg ? 'h-11 w-auto' : 'h-8 w-auto'} />
      <span className="flex items-baseline leading-none">
        <span className={cn('font-display font-extrabold tracking-[-0.02em] text-fg', lg ? 'text-[24px]' : 'text-[19px]')}>ROME VI</span>
        <span className={cn('ml-1 font-script text-accent-fg', lg ? 'text-[28px]' : 'text-[22px]')}>Portal</span>
      </span>
    </span>
  );
}
