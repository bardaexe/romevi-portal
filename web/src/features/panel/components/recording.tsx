// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Circle, Square } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/ui/button';
import { Card, CardHeader } from '@/ui/card';
import { SkeletonRows } from '@/ui/skeleton';
import { useAnswer, useOrder } from '../api';
import { barrier, usePanel } from '../context';
import { count, micros } from '../format';
import { per } from '../figures';
import type { Recording } from '../types';
import { Choose } from './controls';
import { DownloadButton } from './download-button';
import { Failed } from './gate';

const REFRESH_MS = 2_000;
const VIEWER = 'https://www.speedscope.app';
const SPANS: [string, string][] = [
  ['10', '10 seconds'],
  ['30', '30 seconds'],
  ['60', '1 minute'],
  ['300', '5 minutes'],
];

/** Measures what the resources' functions cost, and shows the last recording. */
export function RecordingView({ names }: { names: string[] }) {
  const { id } = usePanel();
  const answer = useAnswer<Recording>(id, 'profiler.status', {}, { every: REFRESH_MS });
  if (answer.isPending) return <SkeletonRows />;
  if (answer.isError) return <Failed error={answer.error} />;
  const recording = answer.data;
  return (
    <div className="flex flex-col gap-4">
      {recording.running ? <Running recording={recording} /> : <Begin names={names} />}
      {recording.error && <Failed error={new Error(recording.error)} />}
      {recording.file && <Last recording={recording} />}
    </div>
  );
}

function Begin({ names }: { names: string[] }) {
  const { id } = usePanel();
  const [name, setName] = useState('');
  const [seconds, setSeconds] = useState('30');
  const start = useOrder(id, 'profiler.start', { changes: ['profiler.status'] });
  return (
    <Card className="p-5">
      <p className="mb-4 text-secondary text-fg-3">Shows which functions take the time. Play as usual while it records.</p>
      <form
        className="flex flex-wrap gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          start.mutate({ ...(name && { resource: name }), seconds: Number(seconds) });
        }}
      >
        <Choose label="Which resource" className="min-w-0 max-sm:w-full" value={name} options={[['', 'All resources'], ...names.map((one): [string, string] => [one, one])]} onChange={setName} />
        <Choose label="How long" value={seconds} options={SPANS} onChange={setSeconds} />
        <Button type="submit" variant="primary" loading={start.isPending}>
          <Circle /> Record
        </Button>
      </form>
    </Card>
  );
}

function Running({ recording }: { recording: Recording }) {
  const { id } = usePanel();
  const stop = useOrder(id, 'profiler.stop', { changes: ['profiler.status'] });
  return (
    <Card className="flex flex-wrap items-center gap-x-4 gap-y-3 p-5">
      <p role="status" className="min-w-0 flex-1 basis-60">
        <span className="font-medium">Recording {recording.resource ?? 'all resources'}</span>
        <span className="block text-secondary text-fg-3">It ends by itself after {recording.seconds} seconds.</span>
      </p>
      <Button loading={stop.isPending} onClick={() => stop.mutate({})}>
        <Square /> Stop now
      </Button>
    </Card>
  );
}

/** The functions that took the most themselves, and the whole as a file. */
function Last({ recording: { file, summary } }: { recording: Recording }) {
  const panel = usePanel();
  const most = Math.max(...summary.map((one) => one.ownMicros), 0);
  return (
    <Card className="overflow-hidden">
      <CardHeader
        title="The last recording"
        description="The functions that took the most time themselves, without those they called."
        action={file && barrier(panel, 'settings', true) === null && <DownloadButton kind="profiler.read" name={file} label="Download" />}
      />
      <ol className="divide-y divide-line">
        {summary.map((one) => (
          <li key={`${one.resource} ${one.file} ${one.line} ${one.function}`} className="px-5 py-2.5">
            <div className="flex items-baseline justify-between gap-4">
              <span className="min-w-0 truncate font-mono text-secondary" title={one.function}>
                {one.function}
              </span>
              <span className="shrink-0 text-secondary text-fg-2 tabular-nums">
                {micros(one.ownMicros)}
              </span>
            </div>
            <div className="mt-0.5 flex items-baseline justify-between gap-4 text-caption text-fg-3 tabular-nums">
              <span className="min-w-0 truncate">
                {one.resource} · {one.file}:{one.line}
              </span>
              <span className="shrink-0">{count(one.calls)} calls</span>
            </div>
            <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-fill-2" aria-hidden>
              <div className="h-full rounded-full bg-accent" style={{ width: `${per(one.ownMicros, most) * 100}%` }} />
            </div>
          </li>
        ))}
        {!summary.length && <li className="px-5 py-3 text-secondary text-fg-3">No script ran in that time.</li>}
      </ol>
      <p className="border-t border-line px-5 py-3 text-secondary text-fg-3">
        The whole recording stays in the server’s profiles folder. Download it and open it at{' '}
        <a className="text-accent-fg hover:underline" href={VIEWER} target="_blank" rel="noreferrer">
          speedscope.app
        </a>
        , which draws it in your browser.
      </p>
    </Card>
  );
}
