// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Link } from 'react-router';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Card, CardHeader } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { dateTime } from '@/lib/format';
import { useDecide, useNames, useStaff, type Names, type Wave, type WaveDetail } from '../api';
import { words } from '../words';
import { Person } from './person';

function About({ wave, names }: { wave: Wave; names: Names }) {
  if (wave.started_by) {
    return (
      <>
        Started by <Person id={wave.started_by} names={names} />, {dateTime(wave.created_at)}. It waits to be confirmed.
      </>
    );
  }
  if (wave.state === 'held') return 'Held because it is larger than usual. It waits for you.';
  return `Planned${wave.run_at ? ` for ${dateTime(wave.run_at)}` : ''}. It runs by itself unless you stop it, with cases that people approved.`;
}

/** A wave ahead: whom it would ban, and confirming or stopping it. */
export function PlannedWave({ wave }: { wave: Wave }) {
  const detail = useStaff<WaveDetail>(`/waves/${wave.id}`);
  const cases = detail.data?.cases ?? [];
  const names = useNames([wave.started_by, ...cases.map((one) => one.account_id)]);
  const [confirming, setConfirming] = useState(false);
  const stop = useDecide(() => toast.success('Stopped. Its cases wait for another wave.'));
  // A planned one runs by itself, unless it is held for its size.
  const needsConfirming = wave.started_by !== null || wave.state === 'held';
  return (
    <Card>
      <CardHeader
        title={`Wave ${wave.number}: ${wave.listed} ${wave.listed === 1 ? 'ban' : 'bans'}`}
        description={<About wave={wave} names={names} />}
        action={
          <span className="flex gap-2">
            <Button size="sm" variant="ghost" loading={stop.isPending} onClick={() => stop.mutate({ path: `/waves/${wave.id}/stop` })}>
              Stop
            </Button>
            {needsConfirming && (
              <Button size="sm" variant="danger" onClick={() => setConfirming(true)}>
                Confirm
              </Button>
            )}
          </span>
        }
      />
      <div className="divide-y divide-line">
        {cases.map((one) => (
          <div key={one.case_id} className="flex flex-wrap items-center gap-x-4 gap-y-1 px-5 py-2.5 text-secondary">
            <Link to={`/staff/bans/cases/${one.case_id}`} className="font-medium text-fg hover:text-accent-fg">
              Case {one.number}
            </Link>
            <Person id={one.account_id} names={names} />
            <span className="text-fg-3">{words(one.category)}</span>
            {one.skip_reason && <span className="ml-auto text-warn">Left out: {words(one.skip_reason)}</span>}
          </div>
        ))}
      </div>
      {confirming && <ConfirmWave wave={wave} onClose={() => setConfirming(false)} />}
    </Card>
  );
}

/** Placing the bans. A wave larger than usual asks for its exact size, so nobody confirms it unread. */
function ConfirmWave({ wave, onClose }: { wave: Wave; onClose: () => void }) {
  const [size, setSize] = useState('');
  const confirm = useDecide(() => {
    toast.success('The bans are placed.');
    onClose();
  });
  const large = wave.listed > wave.size_limit;
  return (
    <Confirm
      open
      onOpenChange={(open) => !open && onClose()}
      title={`Ban ${wave.listed} ${wave.listed === 1 ? 'account' : 'accounts'} from every server?`}
      description={large ? `This is more than usual (${wave.size_limit}). Look at the list again, then type the exact number.` : 'The bans are placed now, and they are permanent.'}
      confirmLabel="Place the bans"
      loading={confirm.isPending}
      confirmDisabled={large && size.trim() !== String(wave.listed)}
      onConfirm={() => confirm.mutate({ path: `/waves/${wave.id}/confirm`, body: large ? { accept_size: wave.listed } : {} })}
    >
      {large && (
        <Field label="How many bans">{(props) => <Input {...props} inputMode="numeric" className="max-w-32 font-mono" value={size} onChange={(e) => setSize(e.target.value)} />}</Field>
      )}
    </Confirm>
  );
}
