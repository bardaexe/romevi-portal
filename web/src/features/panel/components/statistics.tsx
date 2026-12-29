// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChartColumn } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { Skeleton } from '@/ui/skeleton';
import { bytes } from '@/lib/format';
import { useFigures, useForgetFigures } from '../api';
import { usePanel } from '../context';
import { filled, per, points, sum } from '../figures';
import { lasted, millis, percent, plural } from '../format';
import type { Bucket } from '../types';
import { Chart } from './chart';
import { Segments } from './controls';
import { Failed } from './gate';
import { RESPONSE_TIME, SCRIPT_LOAD } from './hint';

const SPANS: [number, string][] = [
  [1, 'Day'],
  [7, 'Week'],
  [30, 'Month'],
  [365, 'Year'],
];
const MICROS_PER_MILLI = 1000;
const MILLIS_PER_SECOND = 1000;

/** What the server counted, by the hour or the day. It is shown while the server is away too. */
export function StatisticsPart() {
  const { id, server } = usePanel();
  const [days, setDays] = useState(7);
  const answer = useFigures(id, days);
  return (
    <>
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <Segments label="How far back" value={days} options={SPANS} onChange={setDays} />
        {server && !server.statistics && <p className="text-secondary text-fg-3">The server sends none now (portal_control.statistics).</p>}
      </div>
      {answer.isPending && <Skeleton className="h-96 w-full" />}
      {answer.isError && <Failed error={answer.error} />}
      {answer.data &&
        (answer.data.length ? (
          <Charts buckets={answer.data} days={days} />
        ) : (
          <Card>
            <Empty icon={ChartColumn} title="Nothing counted in this time">
              The server sends its numbers every few minutes while it runs.
            </Empty>
          </Card>
        ))}
      <Kept />
    </>
  );
}

function Charts({ buckets, days }: { buckets: Bucket[]; days: number }) {
  // The time the page looked: the bars would move while someone points at one otherwise.
  const [now] = useState(() => Date.now());
  const all = filled(buckets, days, now);
  const draw = (value: (bucket: Bucket) => number) => points(all, days, value);
  const total = (value: (bucket: Bucket) => number) => sum(buckets, value);
  const speed = (bucket: Bucket) => per(bucket.answer_micros, bucket.answers) / MICROS_PER_MILLI;
  const scripts = (bucket: Bucket) => per(bucket.script_millis, bucket.seconds * MILLIS_PER_SECOND);
  const most = (value: (bucket: Bucket) => number) => Math.max(...buckets.map(value));
  const seconds = total((bucket) => bucket.seconds);
  return (
    <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
      <Chart title="Most players at once" whole={`${most((bucket) => bucket.players_max)}`} points={draw((bucket) => bucket.players_max)} show={(value) => plural(value, 'player')} />
      <Chart title="Time played, all together" whole={lasted(total((bucket) => bucket.player_seconds))} points={draw((bucket) => bucket.player_seconds)} show={lasted} />
      <Chart title="Joins" whole={`${total((bucket) => bucket.joined)}`} points={draw((bucket) => bucket.joined)} show={(value) => plural(value, 'join')} />
      <Leaving buckets={buckets} />
      <Chart {...RESPONSE_TIME} whole={millis(per(total((bucket) => bucket.answer_micros), total((bucket) => bucket.answers)) / MICROS_PER_MILLI)} points={draw(speed)} show={millis} />
      <Chart {...SCRIPT_LOAD} whole={percent(per(total((bucket) => bucket.script_millis), seconds * MILLIS_PER_SECOND))} points={draw(scripts)} show={percent} />
      <Chart title="Most memory" whole={bytes(most((bucket) => bucket.memory_max))} points={draw((bucket) => bucket.memory_max)} show={bytes} />
      <Chart title="Crashes of the server" whole={`${total((bucket) => bucket.crashes)}`} points={draw((bucket) => bucket.crashes)} show={(value) => plural(value, 'crash', 'crashes')} tone="bad" />
    </div>
  );
}

const WAYS: [string, (bucket: Bucket) => number][] = [
  ['Quit or left', (bucket) => bucket.left_quit],
  ['Launcher closed', (bucket) => bucket.left_launcher],
  ['Lost the connection or removed', (bucket) => bucket.left_lost],
  ['Their game crashed', (bucket) => bucket.left_crashed],
];

function Leaving({ buckets }: { buckets: Bucket[] }) {
  const counts = WAYS.map(([label, value]): [string, number] => [label, sum(buckets, value)]);
  const all = counts.reduce((total, [, count]) => total + count, 0);
  return (
    <Card>
      <CardHeader title="How players left" />
      <CardBody>
        <dl className="flex flex-col gap-3">
          {counts.map(([label, count]) => (
            <div key={label}>
              <div className="flex justify-between gap-3 text-secondary">
                <dt className="text-fg-2">{label}</dt>
                <dd className="text-fg-3 tabular-nums">
                  {count} · {percent(per(count, all))}
                </dd>
              </div>
              <div className="mt-1 h-1 overflow-hidden rounded-full bg-fill-2" aria-hidden>
                <div className="h-full rounded-full bg-accent" style={{ width: `${per(count, all) * 100}%` }} />
              </div>
            </div>
          ))}
        </dl>
      </CardBody>
    </Card>
  );
}

/** What is kept, and the owner's way to delete it. */
function Kept() {
  const { id, owner } = usePanel();
  const [isAsking, setAsking] = useState(false);
  const forget = useForgetFigures(id);
  return (
    <div className="mt-6 flex flex-wrap items-center justify-between gap-3 text-secondary text-fg-3">
      <p className="max-w-[680px]">Sums of the whole server by the hour, without anyone’s name. The portal keeps them for 400 days.</p>
      {owner && (
        <Button size="sm" variant="ghost" onClick={() => setAsking(true)}>
          Delete all
        </Button>
      )}
      <Confirm
        open={isAsking}
        onOpenChange={setAsking}
        title="Delete the statistics?"
        description="Everything counted so far is deleted from the portal. This cannot be undone."
        confirmLabel="Delete all"
        loading={forget.isPending}
        onConfirm={() => forget.mutate(undefined, { onSettled: () => setAsking(false) })}
      />
    </div>
  );
}
