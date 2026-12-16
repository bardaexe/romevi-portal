// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { Check, X } from 'lucide-react';
import { classNames } from '@/lib/class-names';
import { useDebounced } from '@/lib/use-debounced';
import { Spinner } from '@/ui/spinner';
import { availability } from '../api';

/** How long typing must pause before the name is checked. */
const CHECK_DEBOUNCE_MS = 350;
/** How long an answer for one name is kept. */
const ANSWER_STALE_MS = 30_000;

/**
 * Whether a username or email is free, as the person types. The API answers from bloom filters
 * (no database query for most checks); this only asks once the value is locally valid and
 * typing pauses.
 */
export function useAvailability(kind: 'username' | 'email', value: string, valid: boolean) {
  const debounced = useDebounced(value.trim().toLowerCase(), CHECK_DEBOUNCE_MS);
  const enabled = valid && debounced.length > 0 && debounced === value.trim().toLowerCase();
  return useQuery({
    queryKey: ['availability', kind, debounced],
    queryFn: ({ signal }) => availability(kind, debounced, signal),
    enabled,
    staleTime: ANSWER_STALE_MS,
    select: (result) => result[kind] ?? null,
  });
}

export function AvailabilityMark({ state }: { state: boolean | null | undefined | 'loading' }) {
  if (state === undefined || state === null) return null;
  return (
    <span className={classNames('flex items-center gap-1 text-caption', state === 'loading' ? 'text-fg-3' : state ? 'text-ok' : 'text-bad')}>
      {state === 'loading' ? <Spinner className="size-3" /> : state ? <Check className="size-3.5" /> : <X className="size-3.5" />}
      {state === 'loading' ? 'Checking' : state ? 'Available' : 'Taken'}
    </span>
  );
}
