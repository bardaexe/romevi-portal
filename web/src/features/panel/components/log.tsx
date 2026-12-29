// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ScrollText } from 'lucide-react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { ago, dateTime } from '@/lib/format';
import { cameToNothing, did } from '../actions';
import { useLog } from '../api';
import { usePanel } from '../context';
import type { Logged } from '../types';
import { Failed } from './gate';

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

export function LogRow({ line }: { line: Logged }) {
  const problem = cameToNothing(line);
  return (
    <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1 px-5 py-3">
      <p className="min-w-0 flex-1 basis-60 break-words">
        <span className="font-medium">{line.username ?? 'A deleted account'}</span>
        <span className="text-fg-2">
          {' · '}
          {did(line)}
        </span>
      </p>
      {problem && <Badge tone="warn">{problem}</Badge>}
      <time className="text-secondary text-fg-3" dateTime={line.created_at} title={dateTime(line.created_at)}>
        {ago(line.created_at)}
      </time>
    </div>
  );
}
