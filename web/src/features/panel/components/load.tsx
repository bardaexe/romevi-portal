// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { UseQueryResult } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import { Card } from '@/ui/card';
import { SkeletonRows } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { bytes } from '@/lib/format';
import { isNearlyFull, isSlow } from '../attention';
import { count, micros } from '../format';
import type { Load, Resources } from '../types';
import { Choose, Segments } from './controls';
import { Failed } from './gate';

interface Column {
  name: string;
  /** What it is sorted by, the most first. */
  by: (load: Load) => number;
  show: (load: Load) => ReactNode;
  isMuch?: (load: Load) => boolean;
}

const memory: Column = {
  name: 'Memory',
  by: (load) => load.memoryBytes,
  show: (load) => (
    <>
      {bytes(load.memoryBytes)}
      <span className="text-fg-4"> / {bytes(load.memoryLimitBytes)}</span>
    </>
  ),
  isMuch: (load) => isNearlyFull(load.memoryBytes, load.memoryLimitBytes),
};

/** Both ways of something, as `out` and `in`. */
const ways = (out: string, into: string) => (
  <>
    <span className="sr-only">out </span>
    <span aria-hidden>↑ </span>
    {out}
    <span className="sr-only">, in </span>
    <span aria-hidden> ↓ </span>
    {into}
  </>
);

const NOW: Column[] = [
  { name: 'Script time', by: (load) => load.scriptMicrosPerSecond, show: (load) => `${micros(load.scriptMicrosPerSecond)}/s`, isMuch: (load) => isSlow(load.scriptMicrosPerSecond) },
  { name: 'Longest turn', by: (load) => load.turnLongestMicros, show: (load) => micros(load.turnLongestMicros) },
  memory,
  {
    name: 'Traffic',
    by: (load) => load.sentBytesPerSecond + load.receivedBytesPerSecond,
    show: (load) => ways(`${bytes(load.sentBytesPerSecond)}/s`, `${bytes(load.receivedBytesPerSecond)}/s`),
  },
  { name: 'Events', by: (load) => load.eventsInPerSecond + load.eventsOutPerSecond, show: (load) => ways(`${count(load.eventsOutPerSecond)}/s`, `${count(load.eventsInPerSecond)}/s`) },
  { name: 'Database', by: (load) => load.databaseMicrosPerSecond, show: (load) => (load.databaseCallsPerSecond ? `${count(load.databaseCallsPerSecond)}/s, ${micros(load.databaseMicrosPerSecond)}` : '–') },
];

const TOTAL: Column[] = [
  { name: 'Script time', by: ({ total }) => total.scriptMicros, show: ({ total }) => micros(total.scriptMicros) },
  memory,
  { name: 'Traffic', by: ({ total }) => total.sentBytes + total.receivedBytes, show: ({ total }) => ways(bytes(total.sentBytes), bytes(total.receivedBytes)) },
  { name: 'Events', by: ({ total }) => total.eventsIn + total.eventsOut, show: ({ total }) => ways(count(total.eventsOut), count(total.eventsIn)) },
  { name: 'Database', by: ({ total }) => total.databaseMicros, show: ({ total }) => (total.databaseCalls ? `${count(total.databaseCalls)}, ${micros(total.databaseMicros)}` : '–') },
];

/** What each running resource takes: its scripts' time, memory, traffic, events and database calls. */
export function LoadView({ answer }: { answer: UseQueryResult<Resources> }) {
  const [span, setSpan] = useState<'now' | 'total'>('now');
  const [sorted, setSorted] = useState('Script time');
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const loads = answer.data.figures?.resources ?? [];
  if (!loads.length) return <p className="text-secondary text-fg-3">No resource runs, or none was measured yet.</p>;
  const columns = span === 'now' ? NOW : TOTAL;
  // The longest turn is only known of now.
  const order = columns.find(({ name }) => name === sorted) ?? columns[0] ?? memory;
  return (
    <>
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <Segments
          label="Of what time"
          value={span}
          options={[
            ['now', 'Now'],
            ['total', 'Since each started'],
          ]}
          onChange={setSpan}
        />
        <Choose label="Sorted by" value={order.name} options={columns.map(({ name }) => [name, `Most ${name.toLowerCase()} first`])} onChange={setSorted} />
      </div>
      <Card className="overflow-x-auto">
        <Table columns={columns} loads={loads.toSorted((one, other) => order.by(other) - order.by(one))} />
      </Card>
      <p className="mt-4 max-w-[680px] text-secondary text-fg-3">
        All scripts share one processor core. {span === 'now' && 'A turn is one go of a resource; a long one makes the others wait. '}↑ is what the server sends to players, ↓ what comes from them.
      </p>
    </>
  );
}

/** A table; on a phone each resource is a block of its own with the columns' names in it. */
function Table({ columns, loads }: { columns: Column[]; loads: Load[] }) {
  return (
    <table role="table" className="w-full text-secondary tabular-nums max-md:block">
      <thead role="rowgroup" className="max-md:sr-only">
        <tr role="row" className="border-b border-line text-caption text-fg-3">
          <th role="columnheader" className="px-2 py-2.5 pl-5 text-left font-medium">
            Resource
          </th>
          {columns.map(({ name }) => (
            <th key={name} role="columnheader" className="px-2 py-2.5 text-right font-medium last:pr-5">
              {name}
            </th>
          ))}
        </tr>
      </thead>
      <tbody role="rowgroup" className="divide-y divide-line max-md:block">
        {loads.map((load) => (
          <tr key={load.name} role="row" className="max-md:block max-md:px-5 max-md:py-3">
            <th role="rowheader" className="max-w-40 truncate px-2 py-2.5 pl-5 text-left text-body font-medium max-md:block max-md:p-0 max-md:pb-1">
              {load.name}
            </th>
            {columns.map(({ name, show, isMuch }) => (
              <td
                key={name}
                role="cell"
                data-label={name}
                className={classNames(
                  'px-2 py-2.5 text-right whitespace-nowrap last:pr-5 max-md:flex max-md:justify-between max-md:px-0 max-md:py-0.5 max-md:last:pr-0 max-md:before:text-fg-3 max-md:before:content-[attr(data-label)]',
                  isMuch?.(load) ? 'text-warn' : 'text-fg-2',
                )}
              >
                <span>{show(load)}</span>
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}
