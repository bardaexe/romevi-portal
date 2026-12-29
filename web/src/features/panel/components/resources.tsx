// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { UseQueryResult } from '@tanstack/react-query';
import { Boxes, Play, RotateCw, Square } from 'lucide-react';
import { useState } from 'react';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { useAnswer, useOrder } from '../api';
import { usePanel } from '../context';
import { isSlow } from '../attention';
import { millis, plural } from '../format';
import type { Resource, Resources as Listed } from '../types';
import { Segments } from './controls';
import { Failed, Gate, NotInThisBuild } from './gate';
import { LoadView } from './load';
import { RecordingView } from './recording';

const REFRESH_MS = 5_000;
const MICROS_PER_MILLI = 1000;
/** With fewer, a search is in the way. */
const SEARCH_FROM = 8;

type View = 'all' | 'load' | 'recordings';
const VIEWS: [View, string][] = [
  ['all', 'All'],
  ['load', 'Load'],
  ['recordings', 'Recordings'],
];

export function ResourcesPart() {
  return (
    <Gate right="resources" running>
      <Resources />
    </Gate>
  );
}

function Resources() {
  const { id, server } = usePanel();
  const [view, setView] = useState<View>('all');
  const answer = useAnswer<Listed>(id, 'resources.list', {}, { every: REFRESH_MS });
  const hasProfiler = !server?.state || server.state.has.includes('figures');
  return (
    <>
      <div className="mb-4">
        <Segments label="What to see of the resources" value={view} options={VIEWS} onChange={setView} />
      </div>
      {view === 'all' && <List answer={answer} />}
      {view !== 'all' && !hasProfiler && <NotInThisBuild what="Load, memory, traffic and recordings" />}
      {view === 'load' && hasProfiler && <LoadView answer={answer} />}
      {view === 'recordings' && hasProfiler && <RecordingView names={(answer.data?.resources ?? []).filter((one) => one.state === 'running').map((one) => one.name)} />}
    </>
  );
}

function List({ answer }: { answer: UseQueryResult<Listed> }) {
  const [text, setText] = useState('');
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const { resources } = answer.data;
  if (!resources.length) {
    return (
      <Card>
        <Empty icon={Boxes} title="No resources">
          Put them in the server’s resources folder, or begin from a template under Set-up.
        </Empty>
      </Card>
    );
  }
  const wanted = text.trim().toLowerCase();
  const shown = resources.filter((resource) => resource.name.toLowerCase().includes(wanted));
  const running = resources.filter((resource) => resource.state === 'running').length;
  return (
    <>
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <p className="text-secondary text-fg-3 tabular-nums">
          {plural(resources.length, 'resource')}, {running} running. The time is what its scripts take in each second.
        </p>
        {resources.length >= SEARCH_FROM && <Input type="search" aria-label="Search resources" placeholder="Search" className="sm:w-52" value={text} onChange={(e) => setText(e.target.value)} />}
      </div>
      <Card className="divide-y divide-line overflow-hidden">
        {shown.map((resource) => (
          <ResourceRow key={resource.name} resource={resource} />
        ))}
        {!shown.length && <p className="px-5 py-4 text-secondary text-fg-3">No resource has that in its name.</p>}
      </Card>
    </>
  );
}

function ResourceRow({ resource }: { resource: Resource }) {
  const { id } = usePanel();
  const run = useOrder(id, 'resources.run', { changes: ['resources.list'] });
  const micros = resource.script_micros_per_second;
  const isRunning = resource.state === 'running';
  const act = (action: 'start' | 'stop' | 'restart') => run.mutate({ action, name: resource.name });
  return (
    <div className="flex items-center gap-x-3 px-5 py-3 sm:gap-x-4">
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{resource.name}</span>
          {resource.state === 'stopped' && <Badge>Stopped</Badge>}
          {resource.state === 'failed' && <Badge tone="danger">Did not start</Badge>}
          {resource.from_portal && <Badge tone="accent">From the portal</Badge>}
        </div>
        {resource.error ? (
          <p className="mt-0.5 text-secondary break-words text-bad">{resource.error}</p>
        ) : (
          resource.category && <p className="mt-0.5 truncate text-secondary text-fg-3">{resource.category}</p>
        )}
      </div>
      {isRunning && micros !== null && <span className={`text-secondary tabular-nums ${isSlow(micros) ? 'text-warn' : 'text-fg-3'}`}>{millis(micros / MICROS_PER_MILLI)}</span>}
      <div className="flex gap-1">
        {isRunning ? (
          <>
            <Button size="icon-sm" variant="ghost" disabled={run.isPending} aria-label={`Restart ${resource.name}`} title="Restart" onClick={() => act('restart')}>
              <RotateCw />
            </Button>
            <Button size="icon-sm" variant="ghost" disabled={run.isPending} aria-label={`Stop ${resource.name}`} title="Stop" onClick={() => act('stop')}>
              <Square />
            </Button>
          </>
        ) : (
          <Button size="icon-sm" variant="ghost" disabled={run.isPending} aria-label={`Start ${resource.name}`} title="Start" onClick={() => act('start')}>
            <Play />
          </Button>
        )}
      </div>
    </div>
  );
}
