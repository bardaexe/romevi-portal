// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Archive, Download, RotateCcw, Trash2 } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { bytes, dateTime } from '@/lib/format';
import { toastError } from '@/lib/feedback';
import { useAnswer, useOrder } from '../api';
import { usePanel } from '../context';
import { downloadBackup } from '../download';
import { iso } from '../format';
import type { Backup, Backups } from '../types';
import { Failed, Gate, NotInThisBuild } from './gate';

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
  const restore = useOrder(id, 'backups.restore', { done: 'It is put back at the next start.', changes: ['backups.list'] });
  const remove = useOrder(id, 'backups.remove', { done: 'The backup was deleted.', changes: ['backups.list'] });
  const cancel = useOrder(id, 'backups.cancel', { done: 'The databases stay as they are.', changes: ['backups.list'] });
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
      {state.restore && (
        <div role="status" className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-warn/20 bg-warn/8 px-4 py-3 text-body text-warn">
          The next start puts back {state.restore}. Restart the server to do it now.
          <Button size="sm" loading={cancel.isPending} onClick={() => cancel.mutate({})}>
            Call it off
          </Button>
        </div>
      )}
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
            ? `At the next start the databases become as they were on ${dateTime(iso(picked.backup.made))}. What happened since is lost; a copy of today’s is made first.`
            : 'It is deleted from the server’s machine. This cannot be undone.'
        }
        confirmLabel={picked?.way === 'restore' ? 'Put it back' : 'Delete'}
        loading={chosen.isPending}
        onConfirm={() => picked && chosen.mutate({ name: picked.backup.name }, { onSettled: () => setPicked(null) })}
      />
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
        <DownloadButton backup={backup} />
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

/** Downloads the backup through the portal; pressed again, it stops. */
function DownloadButton({ backup }: { backup: Backup }) {
  const { id } = usePanel();
  const [done, setDone] = useState<number | null>(null);
  const stop = useRef<AbortController | null>(null);
  useEffect(() => () => stop.current?.abort(), []);
  const download = async () => {
    const running = new AbortController();
    stop.current = running;
    setDone(0);
    try {
      await downloadBackup(id, backup.name, setDone, running.signal);
    } catch (error) {
      if (!running.signal.aborted) toastError(error, 'The download did not finish. Try again.');
    }
    setDone(null);
  };
  if (done !== null) {
    return (
      <Button size="sm" variant="ghost" aria-label="Stop the download" className="tabular-nums" onClick={() => stop.current?.abort()}>
        {Math.round(done * 100)} %
      </Button>
    );
  }
  return (
    <Button size="icon-sm" variant="ghost" aria-label="Download" title="Download" onClick={() => void download()}>
      <Download />
    </Button>
  );
}
