// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Archive, RotateCcw, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { bytes, dateTime } from '@/lib/format';
import { useAnswer, useOrder } from '../api';
import { barrier, usePanel } from '../context';
import { iso } from '../format';
import type { Backup, Backups } from '../types';
import { ConfirmIdentity } from './confirm-identity';
import { DownloadButton } from './download-button';
import { Failed, Gate, NotInThisBuild } from './gate';
import { CloseDialog } from './power';

const REFRESH_MS = 5_000;
const NOTE_MAX = 200;
const KIND: Record<Backup['kind'], string | null> = { scheduled: 'Scheduled', manual: null, 'before-restore': 'Before a restore' };

export function BackupsPart() {
  const { server } = usePanel();
  return (
    <Gate right="backups" running>
      {!server?.state || server.state.has.includes('backups') ? <List /> : <NotInThisBuild what="Backups" />}
    </Gate>
  );
}

function List() {
  const { id } = usePanel();
  const answer = useAnswer<Backups>(id, 'backups.list', {}, { every: REFRESH_MS });
  const [note, setNote] = useState('');
  const [picked, setPicked] = useState<{ way: 'restore' | 'remove'; backup: Backup } | null>(null);
  const make = useOrder(id, 'backups.make', { done: 'The backup has begun.', changes: ['backups.list'] });
  const restore = useOrder(id, 'backups.restore', { done: 'The backup is being checked.', changes: ['backups.list'] });
  const remove = useOrder(id, 'backups.remove', { done: 'The backup was deleted.', changes: ['backups.list'] });
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const { backups, state } = answer.data;
  const chosen = picked?.way === 'restore' ? restore : remove;
  return (
    <>
      <form
        className="mb-4 flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          make.mutate({ note: note.trim() }, { onSuccess: () => setNote('') });
        }}
      >
        <Input aria-label="A note for the backup" placeholder="A note, if you like" className="flex-1 basis-52" value={note} maxLength={NOTE_MAX} onChange={(e) => setNote(e.target.value)} />
        <Button type="submit" variant="primary" loading={make.isPending || !!state.running}>
          <Archive /> {state.running ? 'Making one' : 'Back up now'}
        </Button>
      </form>
      <Restoring backups={backups} state={state} />
      {state.read?.error && <p className="mb-4 text-secondary text-bad">The backup {state.read.name} is not put back: {state.read.error}</p>}
      {state.last?.error && <p className="mb-4 text-secondary text-bad">The last one failed: {state.last.error}</p>}
      <Card className="divide-y divide-line overflow-hidden">
        {backups.map((backup) => (
          <BackupRow key={backup.name} backup={backup} onPick={(way) => setPicked({ way, backup })} />
        ))}
        {!backups.length && (
          <Empty icon={Archive} title="No backups yet">
            They are kept on the server’s machine.
          </Empty>
        )}
      </Card>
      <p className="mt-4 text-secondary text-fg-3">{state.next ? `The next scheduled one: ${dateTime(iso(state.next))}. ` : ''}Keep a copy away from the server’s machine too.</p>
      <Confirm
        open={!!picked}
        onOpenChange={() => setPicked(null)}
        title={picked?.way === 'restore' ? 'Put this backup back?' : 'Delete this backup?'}
        description={
          picked?.way === 'restore'
            ? `The server has to restart for it. The players’ profiles and bans, the world with everyone’s money and vehicles, and all that the resources saved become as they were on ${dateTime(iso(picked.backup.made))}. What happened since is lost, for every player. The settings and the resources stay, and a backup of what is there now is made first.`
            : 'It is deleted from the server’s machine. This cannot be undone.'
        }
        confirmLabel={picked?.way === 'restore' ? 'Check it first' : 'Delete'}
        loading={chosen.isPending}
        onConfirm={() => picked && chosen.mutate({ name: picked.backup.name }, { onSettled: () => setPicked(null) })}
      >
        <ConfirmIdentity />
      </Confirm>
    </>
  );
}

/** A backup on its way back: being checked, or waiting for the restart, which is asked about once more. */
function Restoring({ backups, state }: Backups) {
  const panel = usePanel();
  const [restarting, setRestarting] = useState(false);
  const cancel = useOrder(panel.id, 'backups.cancel', { done: 'Everything stays as it is.', changes: ['backups.list'] });
  const name = state.restore ?? (state.reading?.restore ? state.reading.name : null);
  if (!name) return null;
  const backup = backups.find((one) => one.name === name);
  const called = backup ? `the backup of ${dateTime(iso(backup.made))}` : `the backup ${name}`;
  const server = panel.server?.state;
  const canRestart = !!server?.kept && barrier(panel, 'power', true) === null;
  return (
    <>
      <div role="status" className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-warn/20 bg-warn/8 px-4 py-3 text-body text-warn">
        <p className="flex-1 basis-64">
          {state.restore
            ? `The next restart puts back ${called}, whatever the restart is for.${canRestart ? '' : ' Restart it on its machine, or ask someone who may restart it here.'}`
            : `Checking ${called}. Nothing changes yet.`}
        </p>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" loading={cancel.isPending} onClick={() => cancel.mutate({})}>
            Call it off
          </Button>
          {state.restore && canRestart && (
            <Button size="sm" variant="danger" onClick={() => setRestarting(true)}>
              <RotateCcw /> Restart and put it back
            </Button>
          )}
        </div>
      </div>
      {restarting && state.restore && (
        <CloseDialog
          way="restart"
          players={server?.players ?? 0}
          loss={`This puts back ${called}. Everything that happened on the server since is lost.`}
          onClose={() => setRestarting(false)}
        />
      )}
    </>
  );
}

function BackupRow({ backup, onPick }: { backup: Backup; onPick: (way: 'restore' | 'remove') => void }) {
  const kind = KIND[backup.kind];
  return (
    <div className="flex items-center gap-x-3 px-5 py-3 sm:gap-x-4">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
          <span className="font-medium whitespace-nowrap tabular-nums">{dateTime(iso(backup.made))}</span>
          {kind && <Badge>{kind}</Badge>}
        </div>
        <p className="mt-0.5 truncate text-secondary text-fg-3">
          {bytes(backup.bytes)}
          {backup.note && ` · ${backup.note}`}
        </p>
      </div>
      <div className="flex gap-1">
        <DownloadButton kind="backups.read" name={backup.name} />
        <Button size="icon-sm" variant="ghost" aria-label="Put it back" title="Put it back" onClick={() => onPick('restore')}>
          <RotateCcw />
        </Button>
        <Button size="icon-sm" variant="ghost" aria-label="Delete" title="Delete" onClick={() => onPick('remove')}>
          <Trash2 />
        </Button>
      </div>
    </div>
  );
}
