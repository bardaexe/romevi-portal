// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { classNames } from '@/lib/class-names';

/** A plain drop-down in the portal's look. */
export function Choose({ id, label, value, options, onChange, className }: { id?: string; label?: string; value: string; options: [value: string, label: string][]; onChange: (next: string) => void; className?: string }) {
  return (
    <select
      id={id}
      aria-label={label}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      className={classNames(
        'h-9 cursor-pointer rounded-md border border-line bg-fill-1 px-3 text-body text-fg hover:bg-fill-2 focus-visible:border-accent/60 focus-visible:ring-2 focus-visible:ring-accent/25 focus-visible:outline-none pointer-coarse:h-11 [&>option]:bg-raised',
        className,
      )}
    >
      {options.map(([option, text]) => (
        <option key={option} value={option}>
          {text}
        </option>
      ))}
    </select>
  );
}

/** One number with its name. `quiet` for one that is not known now. */
export function Figure({ label, children, quiet }: { label: string; children: ReactNode; quiet?: boolean }) {
  return (
    <div className="min-w-0">
      <dt className="text-caption text-fg-3">{label}</dt>
      <dd className={classNames('mt-1 truncate text-section font-semibold tabular-nums', quiet ? 'text-fg-4' : 'text-fg')}>{children}</dd>
    </div>
  );
}

/** A row of choices of which one holds, such as the days of the statistics. */
export function Segments<T extends string | number>({ label, value, options, onChange }: { label: string; value: T; options: [value: T, label: string][]; onChange: (next: T) => void }) {
  return (
    <div role="group" aria-label={label} className="inline-flex rounded-md border border-line bg-fill-1 p-0.5">
      {options.map(([option, text]) => (
        <button
          key={option}
          type="button"
          aria-pressed={option === value}
          onClick={() => onChange(option)}
          className={classNames(
            'h-7 cursor-pointer rounded-sm px-3 text-secondary font-medium transition-colors duration-150 pointer-coarse:h-10',
            option === value ? 'bg-fill-3 text-fg' : 'text-fg-3 hover:text-fg',
          )}
        >
          {text}
        </button>
      ))}
    </div>
  );
}
