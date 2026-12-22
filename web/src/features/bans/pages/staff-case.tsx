// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { useParams } from 'react-router';
import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { dateTime } from '@/lib/format';
import { hasRole, useMe } from '@/features/session';
import { useDecide, useNames, useStaff, type Case, type CaseDetail, type Names } from '../api';
import { Facts } from '../components/facts';
import { NoteDialog } from '../components/note-dialog';
import { Person } from '../components/person';
import { Loaded, StaffPage } from '../components/staff-page';
import { StoredLink } from '../components/stored-link';
import { iso, words } from '../words';

/** One case with what it rests on, and the decision about it. Looking at it is recorded. */
export function StaffCasePage() {
  const { id = '' } = useParams();
  return (
    <StaffPage title="Case">
      <CaseView id={id} />
    </StaffPage>
  );
}

function CaseView({ id }: { id: string }) {
  const query = useStaff<CaseDetail>(`/cases/${id}`);
  const detail = query.data;
  const names = useNames(detail ? [detail.case.account_id, ...detail.approvals.map((one) => one.staff)] : []);
  return (
    <Loaded query={query}>
      {({ case: one, evidence, missing, approvals }) => (
        <div className="space-y-6">
          <Card>
            <CardBody className="space-y-2">
              <div className="flex flex-wrap items-center gap-3">
                <h2 className="text-lead font-semibold text-fg">Case {one.number}</h2>
                <Person id={one.account_id} names={names} />
                <StoredLink account={one.account_id} />
                <Badge tone={one.state === 'open' ? 'warn' : 'neutral'}>{words(one.state)}</Badge>
                {one.single_person && <Badge>Decided by one person</Badge>}
              </div>
              <p className="text-body text-fg-2">
                {words(one.category)}: {one.label ?? `number ${one.code}`}
              </p>
              <p className="text-secondary text-fg-3">
                Opened {dateTime(one.opened_at)}
                {one.hold_until && ` · waits until ${dateTime(one.hold_until)}`}
                {one.decided_at && ` · decided ${dateTime(one.decided_at)}`}
              </p>
            </CardBody>
          </Card>
          <Card>
            <CardHeader title="What it rests on" description={missing.length ? `Not enough to approve yet: ${missing.map(words).join(', ')}.` : 'Everything that is needed is there.'} />
            {evidence.length ? <Facts rows={evidence} /> : <CardBody className="text-body text-fg-3">Nothing is kept any more.</CardBody>}
          </Card>
          <Decision one={one} complete={!missing.length} approvals={approvals} names={names} />
        </div>
      )}
    </Loaded>
  );
}

type Choice = 'approve' | 'reject' | 'keep';

const ASKS: Record<Choice, { title: string; description: string; confirm: string }> = {
  approve: {
    title: 'Approve this case?',
    description: 'You say that this account cheated and should be banned from every server, for good. The ban is placed with a later wave, not now.',
    confirm: 'Approve',
  },
  reject: { title: 'Close without a ban?', description: 'The case is closed and nobody is banned for it.', confirm: 'Close the case' },
  keep: {
    title: 'Keep this ban?',
    description: 'What the ban rested on is no longer used. You looked at it again and say that it stays.',
    confirm: 'Keep the ban',
  },
};

function Decision({ one, complete, approvals, names }: { one: Case; complete: boolean; approvals: CaseDetail['approvals']; names: Names }) {
  const [choice, setChoice] = useState<Choice | null>(null);
  const decide = useDecide<{ case?: Case }>((answer) => {
    const approved = answer.case?.state === 'open' ? 'Your approval counts. Another one is needed.' : 'Approved. The ban is placed with a later wave.';
    toast.success(choice === 'approve' ? approved : 'Done.');
    setChoice(null);
  });
  const admin = hasRole(useMe().data, 'admin');
  const undecided = one.state === 'open' || one.state === 'pending';
  return (
    <Card>
      <CardHeader title="Decision" description={admin ? 'The service says when a second person is needed.' : 'An admin approves a ban from every server. You can close a case that should not lead to one.'} />
      <CardBody className="space-y-4">
        {approvals.map((approval) => (
          <p key={`${approval.staff}-${approval.at}`} className="text-body text-fg-2">
            Approved by <Person id={approval.staff} names={names} />, {dateTime(iso(approval.at))}
          </p>
        ))}
        <div className="flex flex-wrap gap-2">
          {admin && one.state === 'open' && (
            <Button variant="danger" disabled={!complete} onClick={() => setChoice('approve')}>
              Approve the ban
            </Button>
          )}
          {undecided && <Button onClick={() => setChoice('reject')}>Close without a ban</Button>}
          {admin && one.review_since && <Button onClick={() => setChoice('keep')}>Keep the ban</Button>}
          {!undecided && !one.review_since && <p className="text-body text-fg-3">This case is decided.</p>}
        </div>
      </CardBody>
      {choice && (
        <NoteDialog
          open
          onOpenChange={(open) => !open && setChoice(null)}
          title={ASKS[choice].title}
          description={ASKS[choice].description}
          confirmLabel={ASKS[choice].confirm}
          destructive={choice === 'approve'}
          loading={decide.isPending}
          onConfirm={(note) => decide.mutate({ path: `/cases/${one.id}/${choice}`, body: { note } })}
        />
      )}
    </Card>
  );
}
