// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { date } from '@/lib/format';
import type { Appeal, Ban } from '../api';
import { next } from '../words';

const NOTES = { appeal: null, waiting: 'Your appeal is being read.', new_facts: 'Your appeal was answered below.', done: 'Both your appeals were answered below.' };

/** One ban in force, in plain words, and what the player can do about it. */
export function BanRow({ ban, appeals, onAppeal }: { ban: Ban; appeals: Appeal[]; onAppeal: () => void }) {
  const everywhere = ban.kind === 'global';
  const step = next(appeals, ban.number);
  return (
    <div className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-start sm:justify-between">
      <div className="min-w-0">
        <div className="flex flex-wrap items-center gap-2">
          <h3 className="font-medium text-fg">{everywhere ? 'Banned from every server' : 'Banned from a server'}</h3>
          <Badge tone="danger">Case {ban.number}</Badge>
        </div>
        <p className="mt-1 text-body break-words text-fg-2">{ban.reason}</p>
        <p className="mt-1 text-secondary text-fg-3">
          Since {date(ban.since)}, {ban.until ? `until ${date(ban.until)}` : everywhere ? 'permanent' : 'with no end set'}.{' '}
          {everywhere ? NOTES[step] : "This is the server owner's decision: to appeal, ask them."}
        </p>
      </div>
      {everywhere && (step === 'appeal' || step === 'new_facts') && (
        <Button size="sm" onClick={onAppeal}>
          {step === 'appeal' ? 'Appeal' : 'Appeal with new facts'}
        </Button>
      )}
    </div>
  );
}
