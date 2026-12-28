// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useId } from 'react';
import { REASONS, type Reason } from '../api';

/** One reason of the four. */
export function Reasons({ value, onChange }: { value: Reason | null; onChange: (reason: Reason) => void }) {
  const group = useId();
  return (
    <fieldset className="flex flex-col gap-1">
      <legend className="mb-1.5 text-secondary font-medium text-fg-2">What is wrong with it</legend>
      {REASONS.map(([code, label]) => (
        <label key={code} className="flex h-9 cursor-pointer items-center gap-3 rounded-md px-2.5 text-body text-fg-2 hover:bg-fill-1 hover:text-fg">
          <input type="radio" name={group} value={code} checked={value === code} onChange={() => onChange(code)} className="size-3.5 accent-[var(--color-accent)]" />
          {label}
        </label>
      ))}
    </fieldset>
  );
}
