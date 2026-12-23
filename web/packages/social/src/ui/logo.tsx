// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { classNames } from '../lib/class-names';

/** The ROME VI mark (assets/colorful_no_bg.png, with room for its glow), from the host's `/logo.png`. Size it by height. */
export function Logo({ className = 'h-8 w-auto' }: { className?: string }) {
  return <img src="/logo.png" alt="" draggable={false} className={classNames('select-none', className)} />;
}
