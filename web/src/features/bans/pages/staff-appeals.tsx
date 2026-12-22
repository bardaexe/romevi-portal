// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState, type ReactNode } from 'react';
import { Link } from 'react-router';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody } from '@/ui/card';
import { dateTime } from '@/lib/format';
import { hasRole, useMe } from '@/features/session';
import { useNames, useStaff, type Names, type QueuedAppeal, type Reviewer } from '../api';
import { AppealAnswer } from '../components/appeal-answer';
import { Filters, Pages } from '../components/lists';
import { Person } from '../components/person';
import { PreparedAnswer } from '../components/prepared-answer';
import { Loaded, StaffPage } from '../components/staff-page';
import { StoredLink } from '../components/stored-link';
import { OUTCOMES } from '../words';

const FILTERS = [
  ['open', 'To answer'],
  ['answered', 'Answered'],
] as const;

/** The appeals: those nobody has answered yet, oldest first, and the answered ones, newest first. */
export function StaffAppealsPage() {
  return (
    <StaffPage title="Appeals">
      <Appeals />
    </StaffPage>
  );
}

function Appeals() {
  const [state, setState] = useState<(typeof FILTERS)[number][0]>('open');
  const admin = hasRole(useMe().data, 'admin');
  return (
    <>
      <Filters options={FILTERS} value={state} onChange={setState} />
      {state === 'open' && admin && <NameReviewer />}
      {state === 'open' ? <ToAnswer /> : <Answered />}
    </>
  );
}

/** For an admin with nobody beside them: their own bans deserve someone else's look. */
function NameReviewer() {
  const people = useStaff<Reviewer[]>('/reviewers');
  if (people.data?.length !== 1) return null;
  return (
    <p className="mb-4 rounded-md border border-line bg-fill-1 px-4 py-3 text-body text-fg-2">
      You are the only one who can answer appeals, also those against bans you approved yourself.{' '}
      <Link to="/staff/bans/reviewers" className="font-medium text-accent-fg hover:underline">
        Name a reviewer
      </Link>
      , so that someone else looks at them.
    </p>
  );
}

function ToAnswer() {
  const appeals = useStaff<QueuedAppeal[]>('/appeals');
  const names = useNames(appeals.data?.flatMap((appeal) => [appeal.account_id, appeal.prepared?.prepared_by ?? null]) ?? []);
  return (
    <Loaded query={appeals} empty={(list) => (list.length ? null : 'No appeal waits for an answer.')}>
      {(list) => (
        <div className="space-y-4">
          {list.map((appeal) => (
            <ToAnswerCard key={appeal.id} appeal={appeal} names={names} />
          ))}
        </div>
      )}
    </Loaded>
  );
}

function ToAnswerCard({ appeal, names }: { appeal: QueuedAppeal; names: Names }) {
  const [answering, setAnswering] = useState(false);
  const admin = hasRole(useMe().data, 'admin');
  const { prepared } = appeal;
  return (
    <Card>
      <About appeal={appeal} names={names}>
        {!answering && !prepared && <Button onClick={() => setAnswering(true)}>Answer</Button>}
        {!answering && prepared && <PreparedAnswer appeal={appeal.id} banId={appeal.ban_id} prepared={prepared} names={names} admin={admin} onOther={() => setAnswering(true)} />}
      </About>
      {answering && <AppealAnswer appeal={appeal} onClose={() => setAnswering(false)} />}
    </Card>
  );
}

function Answered() {
  const [before, setBefore] = useState<string | null>(null);
  const appeals = useStaff<QueuedAppeal[]>(`/appeals?state=answered${before ? `&before=${encodeURIComponent(before)}` : ''}`);
  // An older service answers with the open ones, whatever it is asked.
  const list = appeals.data?.filter((appeal) => appeal.decided_at);
  const names = useNames(list?.flatMap((appeal) => [appeal.account_id, appeal.decided_by ?? null]) ?? []);
  return (
    <>
      <Loaded query={{ isPending: appeals.isPending, data: list }} empty={(some) => (some.length ? null : 'No answered appeals here.')}>
        {(some) => (
          <div className="space-y-4">
            {some.map((appeal) => (
              <Card key={appeal.id}>
                <About appeal={appeal} names={names}>
                  <div className="rounded-md border border-line bg-fill-1 px-4 py-3">
                    <p className="text-secondary text-fg-3">
                      Answered by {appeal.decided_by ? <Person id={appeal.decided_by} names={names} /> : 'staff'}, {dateTime(appeal.decided_at!)}
                    </p>
                    {appeal.decided_alone && <p className="text-secondary text-fg-3">They had approved the ban, and nobody else could answer.</p>}
                    {appeal.outcome && OUTCOMES[appeal.outcome] && <p className="mt-1 font-medium text-fg">{OUTCOMES[appeal.outcome]}</p>}
                    <p className="mt-1 text-body leading-relaxed break-words whitespace-pre-wrap text-fg-2">{appeal.reply}</p>
                  </div>
                </About>
              </Card>
            ))}
          </div>
        )}
      </Loaded>
      <Pages last={list?.at(-1)?.decided_at ?? null} onPage={setBefore} />
    </>
  );
}

/** Who appealed which ban, when, and in what words. */
function About({ appeal, names, children }: { appeal: QueuedAppeal; names: Names; children: ReactNode }) {
  return (
    <CardBody className="space-y-3">
      <div className="flex flex-wrap items-center gap-3">
        <Person id={appeal.account_id} names={names} />
        <StoredLink account={appeal.account_id} />
        <Link to={`/staff/bans/bans/${appeal.ban_id}`} className="text-secondary font-medium text-accent-fg hover:underline">
          Ban {appeal.ban_number}
        </Link>
        {appeal.round > 1 && <Badge tone="accent">With new facts</Badge>}
        <span className="ml-auto text-secondary text-fg-3">{dateTime(appeal.created_at)}</span>
      </div>
      <p className="text-body leading-relaxed break-words whitespace-pre-wrap text-fg-2">{appeal.body}</p>
      {children}
    </CardBody>
  );
}
