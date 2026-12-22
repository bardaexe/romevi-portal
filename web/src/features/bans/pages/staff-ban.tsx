// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { dateTime } from '@/lib/format';
import { hasRole, useMe } from '@/features/session';
import { useDecide, useNames, useStaff, type BanDetail } from '../api';
import { BanParts } from '../components/ban-parts';
import { NoteDialog } from '../components/note-dialog';
import { Person } from '../components/person';
import { Loaded, StaffPage } from '../components/staff-page';
import { StoredLink } from '../components/stored-link';
import { iso, words } from '../words';

/** One ban from every server: lifting it, or taking a PC out of it. Looking at it is recorded. */
export function StaffBanPage() {
  const { id = '' } = useParams();
  return (
    <StaffPage title="Ban">
      <BanView id={id} />
    </StaffPage>
  );
}

type Choice = { do: 'lift' } | { do: 'split' } | { do: 'undo'; link: string };

const ASKS = {
  lift: { title: 'Lift this ban?', description: 'The account and the PC can join every server again.', confirm: 'Lift the ban' },
  split: { title: 'Take these parts out?', description: 'The ban no longer recognises a PC by them, and never adds them again. The account stays banned.', confirm: 'Take out' },
  undo: { title: 'Undo this addition?', description: 'Everything it added to the ban goes, and what was added later only because of it.', confirm: 'Undo' },
};

function BanView({ id }: { id: string }) {
  const query = useStaff<BanDetail>(`/bans/${id}`);
  const names = useNames([query.data?.account ?? null]);
  const admin = hasRole(useMe().data, 'admin');
  const [chosen, setChosen] = useState<string[]>([]);
  const [choice, setChoice] = useState<Choice | null>(null);
  const decide = useDecide(() => {
    toast.success('Done.');
    setChosen([]);
    setChoice(null);
  });
  const confirm = (note: string) => {
    if (choice?.do === 'undo') decide.mutate({ path: `/bans/${id}/links/${choice.link}/undo`, body: { note } });
    else if (choice?.do === 'split') decide.mutate({ path: `/bans/${id}/split`, body: { identifiers: chosen, note } });
    else decide.mutate({ path: `/bans/${id}/lift`, body: { note } });
  };
  return (
    <Loaded query={query}>
      {(ban) => (
        <div className="space-y-6">
          <Card>
            <CardBody className="flex flex-wrap items-center gap-3">
              <h2 className="text-lead font-semibold text-fg">Ban {ban.number}</h2>
              <Person id={ban.account} names={names} />
              <StoredLink account={ban.account} />
              <span className="text-secondary text-fg-3">
                {words(ban.category)} · since {dateTime(iso(ban.created_at))}
              </span>
              <Badge tone={ban.lifted ? 'ok' : 'danger'}>{ban.lifted ? 'Lifted' : 'In force'}</Badge>
              <span className="ml-auto flex items-center gap-3">
                {ban.case && (
                  <Link to={`/staff/bans/cases/${ban.case}`} className="text-secondary font-medium text-accent-fg hover:underline">
                    Its case
                  </Link>
                )}
                {admin && !ban.lifted && <Button onClick={() => setChoice({ do: 'lift' })}>Lift the ban</Button>}
              </span>
            </CardBody>
          </Card>
          <Card>
            <CardHeader
              title="What it recognises a PC by"
              description={admin ? 'Take parts out when the PC belongs to someone else.' : undefined}
              action={
                admin &&
                !ban.lifted && (
                  <Button size="sm" disabled={!chosen.length} onClick={() => setChoice({ do: 'split' })}>
                    {chosen.length ? `Take out ${chosen.length}` : 'Take out'}
                  </Button>
                )
              }
            />
            <BanParts ban={ban} fixed={!admin} chosen={chosen} onChange={setChosen} onUndo={ban.lifted || !admin ? undefined : (link) => setChoice({ do: 'undo', link })} />
          </Card>
          {choice && (
            <NoteDialog
              open
              onOpenChange={(open) => !open && setChoice(null)}
              title={ASKS[choice.do].title}
              description={ASKS[choice.do].description}
              confirmLabel={ASKS[choice.do].confirm}
              loading={decide.isPending}
              onConfirm={confirm}
            />
          )}
        </div>
      )}
    </Loaded>
  );
}
