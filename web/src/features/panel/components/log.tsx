// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ScrollText } from 'lucide-react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { ago, dateTime } from '@/lib/format';
import { useLog } from '../api';
import { usePanel } from '../context';
import type { Logged } from '../types';
import { Failed } from './gate';

/** What each action is called here; one without a name shows as the API has it. */
const DID: Record<string, string> = {
  'players.warn': 'Warned',
  'players.kick': 'Kicked',
  'players.ban': 'Banned',
  'players.unban': 'Unbanned',
  'players.note': 'Wrote a note on',
  'players.forget_note': 'Deleted a note on',
  'resources.run': 'Resource:',
  'profiler.start': 'Measured',
  'profiler.stop': 'Stopped measuring',
  'console.run': 'Ran the command',
  'files.write': 'Changed',
  'secrets.set': 'Set the password',
  'power.start': 'Started the server',
  'power.restart': 'Asked for a restart',
  'power.stop': 'Asked for a stop',
  'power.cancel': 'Called off a restart or stop',
  'power.kill': 'Ended the server’s process',
  'backups.make': 'Made a backup',
  'backups.remove': 'Deleted the backup',
  'backups.restore': 'Put back the backup',
  'backups.cancel': 'Called off putting back a backup',
  'backups.read': 'Downloaded the backup',
  'setup.upload': 'Uploaded a template',
  'setup.apply': 'Used the template',
  'people.add': 'Added',
  'people.change': 'Changed the rights of',
  'people.remove': 'Removed',
  'figures.forget': 'Deleted the statistics',
};

const CAME: Record<string, string> = {
  not_allowed: 'Refused by the server',
  unavailable: 'Not possible there',
  server_away: 'Not connected',
  no_answer: 'No answer',
};

export function LogPart() {
  const { id } = usePanel();
  const answer = useLog(id);
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const lines = answer.data.pages.flat();
  if (!lines.length) {
    return (
      <Card>
        <Empty icon={ScrollText} title="Nothing done yet">
          Every action in this panel is written down here, with who did it.
        </Empty>
      </Card>
    );
  }
  return (
    <>
      <Card className="divide-y divide-line overflow-hidden">
        {lines.map((line) => (
          <LogRow key={line.id} line={line} />
        ))}
      </Card>
      <div className="mt-4 flex flex-wrap items-center justify-between gap-3 text-secondary text-fg-3">
        <p>Kept for 400 days. What a command or a file held is never in here.</p>
        {answer.hasNextPage && (
          <Button size="sm" loading={answer.isFetchingNextPage} onClick={() => void answer.fetchNextPage()}>
            Older
          </Button>
        )}
      </div>
    </>
  );
}

function LogRow({ line }: { line: Logged }) {
  return (
    <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1 px-5 py-3">
      <p className="min-w-0 flex-1 basis-60 break-words">
        <span className="font-medium">{line.username ?? 'A deleted account'}</span>
        <span className="text-fg-2">
          {' · '}
          {DID[line.action] ?? line.action} {line.target}
        </span>
      </p>
      {line.outcome !== 'done' && <Badge tone="warn">{CAME[line.outcome] ?? 'Failed'}</Badge>}
      <time className="text-secondary text-fg-3" dateTime={line.created_at} title={dateTime(line.created_at)}>
        {ago(line.created_at)}
      </time>
    </div>
  );
}
