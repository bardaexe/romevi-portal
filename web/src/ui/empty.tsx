// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

/** Empty and error states: one quiet icon, a title, a line, at most one or two small buttons. */
export function Empty({ icon: Icon, title, children, action }: { icon: LucideIcon; title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="mx-auto flex max-w-[440px] flex-col items-center px-6 py-14 text-center">
      <Icon className="mb-4 size-8 text-fg-4" strokeWidth={1.5} aria-hidden />
      <h3 className="font-display text-section font-semibold text-fg">{title}</h3>
      {children && <p className="mt-1 text-body text-fg-3">{children}</p>}
      {action && <div className="mt-5 flex gap-2">{action}</div>}
    </div>
  );
}
