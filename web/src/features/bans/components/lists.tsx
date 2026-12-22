// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Button } from '@/ui/button';
import { classNames } from '@/lib/class-names';

/** Which part of a list is shown. */
export function Filters<T extends string>({ options, value, onChange }: { options: readonly (readonly [T, string])[]; value: T; onChange: (value: T) => void }) {
  return (
    <div className="mb-4 flex flex-wrap gap-1.5">
      {options.map(([option, label]) => (
        <button
          key={label}
          aria-pressed={value === option}
          onClick={() => onChange(option)}
          className={classNames('pressable h-8 cursor-pointer rounded-md px-3 text-secondary pointer-coarse:h-10', value === option ? 'bg-fill-3 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
        >
          {label}
        </button>
      ))}
    </div>
  );
}

/**
 * Paging a list that goes back in time: `last` is the time of the oldest entry shown (null: none),
 * and `onPage` gets the time the next page starts before, or null for the newest.
 */
export function Pages({ last, onPage }: { last: string | null; onPage: (before: string | null) => void }) {
  // The times the pages before this one began at, so "Newer" can go back.
  const [before, setBefore] = useState<string[]>([]);
  const go = (pages: string[]) => {
    setBefore(pages);
    onPage(pages.at(-1) ?? null);
  };
  return (
    <div className="mt-4 flex justify-between">
      <Button variant="ghost" disabled={!before.length} onClick={() => go(before.slice(0, -1))}>
        Newer
      </Button>
      <Button variant="ghost" disabled={!last} onClick={() => last && go([...before, last])}>
        Older
      </Button>
    </div>
  );
}
