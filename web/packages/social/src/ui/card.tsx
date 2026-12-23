// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { HTMLAttributes, ReactNode } from 'react';
import { classNames } from '../lib/class-names';

/** A card as in the launcher: hairline, faint fill, no shadow, no gradient. */
export function Card({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return <div className={classNames('rounded-lg border border-line bg-fill-1', className)} {...props} />;
}

export function CardHeader({ title, description, action }: { title: ReactNode; description?: ReactNode; action?: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 border-b border-line px-5 py-4">
      <div className="min-w-0">
        <h2 className="text-lead font-semibold text-fg">{title}</h2>
        {description && <p className="mt-0.5 text-secondary text-fg-3">{description}</p>}
      </div>
      {action}
    </div>
  );
}

export function CardBody({ className, ...props }: HTMLAttributes<HTMLDivElement>) {
  return <div className={classNames('px-5 py-4', className)} {...props} />;
}
