// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';

/** The one card a sign-in page shows in the middle of the auth layout. */
export function AuthCard({ title, subtitle, children }: { title: string; subtitle?: string; children: ReactNode }) {
  return (
    <div className="glass rounded-xl bg-glass-solid px-6 pt-6 pb-6 sm:px-7">
      <h1 className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{title}</h1>
      {subtitle && <p className="mt-1.5 text-body text-fg-2">{subtitle}</p>}
      <div className="mt-6">{children}</div>
    </div>
  );
}
