// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Link } from 'react-router';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody } from '@/ui/card';
import { dateTime } from '@/lib/format';
import { useNames, useStaff, type Names, type QueuedAppeal } from '../api';
import { AppealAnswer } from '../components/appeal-answer';
import { Person } from '../components/person';
import { Loaded, StaffPage } from '../components/staff-page';

/** The appeals nobody has answered yet, oldest first. */
export function StaffAppealsPage() {
  return (
    <StaffPage title="Appeals">
      <Appeals />
    </StaffPage>
  );
}

function Appeals() {
  const appeals = useStaff<QueuedAppeal[]>('/appeals');
  const names = useNames(appeals.data?.map((appeal) => appeal.account_id) ?? []);
  return (
    <Loaded query={appeals} empty={(list) => (list.length ? null : 'No appeal waits for an answer.')}>
      {(list) => (
        <div className="space-y-4">
          {list.map((appeal) => (
            <AppealCard key={appeal.id} appeal={appeal} names={names} />
          ))}
        </div>
      )}
    </Loaded>
  );
}

function AppealCard({ appeal, names }: { appeal: QueuedAppeal; names: Names }) {
  const [answering, setAnswering] = useState(false);
  return (
    <Card>
      <CardBody className="space-y-3">
        <div className="flex flex-wrap items-center gap-3">
          <Person id={appeal.account_id} names={names} />
          <Link to={`/staff/bans/bans/${appeal.ban_id}`} className="text-secondary font-medium text-accent-fg hover:underline">
            Ban {appeal.ban_number}
          </Link>
          {appeal.round > 1 && <Badge tone="accent">With new facts</Badge>}
          <span className="ml-auto text-secondary text-fg-3">{dateTime(appeal.created_at)}</span>
        </div>
        <p className="text-body leading-relaxed break-words whitespace-pre-wrap text-fg-2">{appeal.body}</p>
        {!answering && <Button onClick={() => setAnswering(true)}>Answer</Button>}
      </CardBody>
      {answering && <AppealAnswer appeal={appeal} onClose={() => setAnswering(false)} />}
    </Card>
  );
}
