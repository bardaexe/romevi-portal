// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardHeader } from '@/ui/card';
import { classNames } from '@/lib/class-names';
import { useState } from 'react';
import { together, troubles, type Trouble } from '../attention';
import { useAnswer, useFigures, useLog } from '../api';
import { barrier, usePanel } from '../context';
import { filled, points } from '../figures';
import { millis, percent, plural } from '../format';
import type { Line, Resources } from '../types';
import { Chart } from './chart';
import { Failed } from './gate';
import { LogRow } from './log';

const RESOURCES_REFRESH_MS = 10_000;
const LINES_REFRESH_MS = 30_000;
/** The newest warnings asked for: more than are shown, for many say the same. */
const LINES_ASKED = 50;
const LINES_SHOWN = 5;
const TROUBLES_SHOWN = 5;
const ACTIONS_SHOWN = 4;
/** Of a line's day and time, the day. */
const DAY_LENGTH = 10;
const MICROS_PER_MILLI = 1000;

/** Opens another part of the panel. */
export type Open = (part: 'console' | 'settings' | 'resources' | 'backups' | 'log', view?: string) => void;

/** What an owner looks for first. Each part stands there only when it has something to say. */
export function Glance({ onOpen }: { onOpen: Open }) {
  const panel = usePanel();
  return (
    <div className="grid grid-cols-1 items-start gap-4 md:grid-cols-2 [&>div]:flex [&>div]:min-w-0 [&>div]:flex-col [&>div]:gap-4 [&>div:empty]:hidden">
      <div>
        <LastDay />
        {barrier(panel, 'console', false) === null && <Warnings onOpen={onOpen} />}
      </div>
      <div>
        {barrier(panel, 'resources', true) === null && <Troubles onOpen={onOpen} />}
        <LastActions onOpen={onOpen} />
      </div>
    </div>
  );
}

/** How many played, by the hour. The portal has it, so it is there while the server is away too. */
function LastDay() {
  const { id } = usePanel();
  const [now] = useState(() => Date.now());
  const { data } = useFigures(id, 1);
  if (!data?.length) return null;
  const most = Math.max(...data.map((bucket) => bucket.players_max));
  return (
    <Chart
      title="Most players at once, last 24 hours"
      whole={plural(most, 'player')}
      points={points(filled(data, 1, now), 1, (bucket) => bucket.players_max)}
      show={(value) => plural(value, 'player')}
    />
  );
}

function Warnings({ onOpen }: { onOpen: Open }) {
  const { id } = usePanel();
  const answer = useAnswer<{ lines: Line[] }>(id, 'console.search', { level: 'warn', days: 1, most: LINES_ASKED }, { every: LINES_REFRESH_MS });
  if (answer.isError) return <Failed error={answer.error} />;
  if (!answer.data?.lines.length) return null;
  const today = answer.data.lines[0]?.at.slice(0, DAY_LENGTH);
  return (
    <Card className="overflow-hidden">
      <CardHeader
        title="Warnings and errors"
        description="The newest, since yesterday."
        action={
          <Button size="sm" onClick={() => onOpen('console', 'search')}>
            Console
          </Button>
        }
      />
      <ul className="divide-y divide-line">
        {together(answer.data.lines)
          .slice(0, LINES_SHOWN)
          .map(({ line, times }) => (
            <li key={line.message} className="px-5 py-2.5">
              <p title={line.message} className={classNames('line-clamp-2 text-secondary break-words', line.level === 'error' ? 'text-bad' : 'text-warn')}>
                <span className="sr-only">{line.level === 'error' ? 'Error: ' : 'Warning: '}</span>
                {line.message}
              </p>
              <p className="mt-0.5 text-caption text-fg-4 tabular-nums">
                {line.at.startsWith(today ?? '') ? line.at.slice(DAY_LENGTH + 1) : line.at} · {line.topic}
                {times > 1 && ` · ${times} times`}
              </p>
            </li>
          ))}
      </ul>
    </Card>
  );
}

const KIND = { failed: 'Did not start', slow: 'Slow', memory: 'Memory nearly full' } as const;

function said(trouble: Trouble): string {
  if (trouble.why === 'failed') return trouble.error ?? 'The log says why.';
  if (trouble.why === 'memory') return `${percent(trouble.share)} of what it may have.`;
  return `Its scripts take ${millis(trouble.micros / MICROS_PER_MILLI)} of every second.`;
}

function Troubles({ onOpen }: { onOpen: Open }) {
  const { id } = usePanel();
  const answer = useAnswer<Resources>(id, 'resources.list', {}, { every: RESOURCES_REFRESH_MS });
  if (answer.isError) return <Failed error={answer.error} />;
  const found = answer.data ? troubles(answer.data) : [];
  if (!found.length) return null;
  const more = found.length - TROUBLES_SHOWN;
  return (
    <Card className="overflow-hidden">
      <CardHeader
        title="Resources to look at"
        action={
          <Button size="sm" onClick={() => onOpen('resources')}>
            Resources
          </Button>
        }
      />
      <ul className="divide-y divide-line">
        {found.slice(0, TROUBLES_SHOWN).map((trouble) => (
          <li key={`${trouble.name} ${trouble.why}`} className="px-5 py-2.5">
            <p className="flex items-center gap-2">
              <span className="truncate font-medium">{trouble.name}</span>
              <Badge tone={trouble.why === 'failed' ? 'danger' : 'warn'}>{KIND[trouble.why]}</Badge>
            </p>
            <p className="mt-0.5 line-clamp-2 text-secondary break-words text-fg-3">{said(trouble)}</p>
          </li>
        ))}
        {more > 0 && <li className="px-5 py-2.5 text-secondary text-fg-3">And {more} more.</li>}
      </ul>
    </Card>
  );
}

function LastActions({ onOpen }: { onOpen: Open }) {
  const { id } = usePanel();
  const { data } = useLog(id);
  const lines = data?.pages[0]?.slice(0, ACTIONS_SHOWN) ?? [];
  if (!lines.length) return null;
  return (
    <Card className="overflow-hidden">
      <CardHeader
        title="Last actions"
        action={
          <Button size="sm" onClick={() => onOpen('log')}>
            Log
          </Button>
        }
      />
      <div className="divide-y divide-line">
        {lines.map((line) => (
          <LogRow key={line.id} line={line} />
        ))}
      </div>
    </Card>
  );
}
