// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { dateTime } from '@/lib/format';
import { useNames, useStaff, type AuditEntry } from '../api';
import { Person } from '../components/person';
import { Loaded, StaffPage } from '../components/staff-page';
import { ids, shown, words } from '../words';

/** Who looked at what and who decided what, newest first. The service writes it; nobody edits it. */
export function StaffRecordPage() {
  return (
    <StaffPage title="Record">
      <Entries />
    </StaffPage>
  );
}

function Entries() {
  // The times the pages before this one began at, so "Newer" can go back.
  const [before, setBefore] = useState<string[]>([]);
  const from = before.at(-1);
  const entries = useStaff<AuditEntry[]>(`/audit${from ? `?before=${encodeURIComponent(from)}` : ''}`);
  const mentioned = ids(entries.data?.map((entry) => entry.detail) ?? []);
  const names = useNames([...(entries.data?.map((entry) => entry.staff_id) ?? []), ...mentioned], mentioned);
  const last = entries.data?.at(-1);
  return (
    <>
      <Loaded query={entries} empty={(list) => (list.length ? null : 'Nothing is recorded here.')}>
        {(list) => (
          <Card className="divide-y divide-line">
            {list.map((entry) => (
              <div key={entry.id} className="flex flex-wrap items-baseline gap-x-4 gap-y-1 px-5 py-3 text-secondary">
                <span className="w-44 shrink-0 text-fg-3">{dateTime(entry.at)}</span>
                <span className="w-36 shrink-0 truncate">{entry.staff_id ? <Person id={entry.staff_id} names={names} /> : <span className="text-fg-3">The service</span>}</span>
                <span className="font-medium text-fg">{words(entry.action)}</span>
                <span className="min-w-0 break-words text-fg-3">
                  {Object.entries(entry.detail)
                    .map(([key, value]) => `${words(key)}: ${shown(value, names, dateTime)}`)
                    .join(' · ')}
                </span>
              </div>
            ))}
          </Card>
        )}
      </Loaded>
      <div className="mt-4 flex justify-between">
        <Button variant="ghost" disabled={!before.length} onClick={() => setBefore(before.slice(0, -1))}>
          Newer
        </Button>
        <Button variant="ghost" disabled={!last} onClick={() => last && setBefore([...before, last.at])}>
          Older
        </Button>
      </div>
    </>
  );
}
