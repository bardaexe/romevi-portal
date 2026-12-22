// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { dateTime } from '@/lib/format';
import { useDecide, useGuardStatus, useNames, useStaff, type Case, type Wave } from '../api';
import { Person } from '../components/person';
import { PlannedWave } from '../components/planned-wave';
import { Loaded, StaffPage } from '../components/staff-page';
import { words } from '../words';

/** Whether a wave has not run yet. */
const ahead = (wave: Wave) => wave.state === 'waiting' || wave.state === 'held';

/** Placing approved bans together: what waits, the waves that are planned, and those that ran. */
export function StaffWavesPage() {
  return (
    <StaffPage title="Waves">
      <Waves />
    </StaffPage>
  );
}

function Waves() {
  const waves = useStaff<Wave[]>('/waves');
  return (
    <div className="space-y-6">
      <Controls waits={waves.data?.some((wave) => ahead(wave) && wave.started_by !== null) ?? false} />
      <Loaded query={waves} empty={(list) => (list.length ? null : 'There was no wave yet.')}>
        {(list) => (
          <>
            {list.filter(ahead).map((wave) => (
              <PlannedWave key={wave.id} wave={wave} />
            ))}
            <Earlier waves={list.filter((wave) => !ahead(wave))} />
          </>
        )}
      </Loaded>
    </div>
  );
}

/** Starting a wave, and the switch that stops all of them. `waits`: one already waits. */
function Controls({ waits }: { waits: boolean }) {
  const pending = useStaff<Case[]>('/pending');
  const stopped = useGuardStatus().data?.service?.waves_stopped ?? false;
  const start = useDecide(() => toast.success('The wave has its list now. Look at it, then confirm.'));
  const turn = useDecide(() => toast.success('Done.'));
  const count = pending.data?.length;
  return (
    <Card>
      <CardBody className="flex flex-wrap items-center gap-3">
        <p className="mr-auto text-body text-fg-2">
          {stopped ? 'Waves are switched off: no ban is placed until you switch them on.' : `${count ?? '…'} approved ${count === 1 ? 'case waits' : 'cases wait'} for a wave.`}
        </p>
        <Button loading={turn.isPending} onClick={() => turn.mutate({ path: '/waves/switch', body: { stopped: !stopped } })}>
          {stopped ? 'Switch waves on' : 'Switch all waves off'}
        </Button>
        <Button variant="primary" disabled={stopped || waits} loading={start.isPending} onClick={() => start.mutate({ path: '/waves' })}>
          Start a wave now
        </Button>
      </CardBody>
      <p className="border-t border-line px-5 py-3 text-secondary text-fg-3">
        Starting one only makes its list. The bans are placed once it is confirmed, by another person if there is one.
      </p>
    </Card>
  );
}

function Earlier({ waves }: { waves: Wave[] }) {
  const names = useNames(waves.flatMap((wave) => [wave.started_by, wave.confirmed_by]));
  if (!waves.length) return null;
  return (
    <Card>
      <CardHeader title="Earlier waves" />
      <div className="divide-y divide-line">
        {waves.map((wave) => (
          <div key={wave.id} className="flex flex-wrap items-center gap-x-4 gap-y-1 px-5 py-3 text-secondary text-fg-3">
            <span className="font-medium text-fg">Wave {wave.number}</span>
            <Badge tone={wave.state === 'applied' ? 'ok' : 'neutral'}>{words(wave.state)}</Badge>
            <span>
              {wave.applied} {wave.applied === 1 ? 'ban' : 'bans'}
            </span>
            {wave.started_by && (
              <span>
                started by <Person id={wave.started_by} names={names} />
              </span>
            )}
            {wave.confirmed_by && (
              <span>
                confirmed by <Person id={wave.confirmed_by} names={names} />
              </span>
            )}
            <span className="ml-auto">{dateTime(wave.finished_at ?? wave.created_at)}</span>
          </div>
        ))}
      </div>
    </Card>
  );
}
