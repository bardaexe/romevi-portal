// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Link } from 'react-router';
import { Badge } from '@/ui/badge';
import { Card } from '@/ui/card';
import { classNames } from '@/lib/class-names';
import { dateTime } from '@/lib/format';
import { useNames, useStaff, type Case } from '../api';
import { Person } from '../components/person';
import { Loaded, StaffPage } from '../components/staff-page';
import { words } from '../words';

const FILTERS = [
  ['open', 'To decide'],
  ['pending', 'Approved, waiting'],
  ['review', 'To look at again'],
  ['', 'All'],
] as const;

/** The cases, newest first. */
export function StaffCasesPage() {
  return (
    <StaffPage title="Bans">
      <Cases />
    </StaffPage>
  );
}

function Cases() {
  const [state, setState] = useState<string>('open');
  const cases = useStaff<Case[]>(`/cases${state ? `?state=${state}` : ''}`);
  const names = useNames(cases.data?.map((one) => one.account_id) ?? []);
  return (
    <>
      <div className="mb-4 flex flex-wrap gap-1.5">
        {FILTERS.map(([value, label]) => (
          <button
            key={label}
            aria-pressed={state === value}
            onClick={() => setState(value)}
            className={classNames('pressable h-8 cursor-pointer rounded-md px-3 text-secondary pointer-coarse:h-10', state === value ? 'bg-fill-3 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
          >
            {label}
          </button>
        ))}
      </div>
      <Loaded query={cases} empty={(list) => (list.length ? null : 'No cases here.')}>
        {(list) => (
          <Card className="divide-y divide-line">
            {list.map((one) => (
              <div key={one.id} className="flex flex-wrap items-center gap-x-4 gap-y-1 px-5 py-3.5">
                <Link to={`/staff/bans/cases/${one.id}`} className="font-medium text-fg hover:text-accent-fg">
                  Case {one.number}
                </Link>
                <Person id={one.account_id} names={names} />
                <span className="text-secondary text-fg-3">{words(one.category)}</span>
                <span className="ml-auto text-secondary text-fg-3">{dateTime(one.opened_at)}</span>
                <Badge tone={one.state === 'open' ? 'warn' : 'neutral'}>{words(one.state)}</Badge>
                {one.review_since && <Badge tone="danger">Look again</Badge>}
              </div>
            ))}
          </Card>
        )}
      </Loaded>
    </>
  );
}
