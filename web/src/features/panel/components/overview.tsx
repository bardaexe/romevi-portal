// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { CalendarClock, TriangleAlert } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { bytes } from '@/lib/format';
import { useOrder } from '../api';
import { usePanel } from '../context';
import { lasted, millis, percent } from '../format';
import type { KeeperState, Planned, ServerState } from '../types';
import { Figure } from './controls';
import { Gate } from './gate';

export function OverviewPart({ onOpen }: { onOpen: (part: 'console' | 'settings') => void }) {
  const { server, keeper } = usePanel();
  return (
    <Gate right="view">
      <div className="flex flex-col gap-6">
        {server?.state?.restart && <PlannedNotice planned={server.state.restart} />}
        {!server && keeper?.state && <DownNotice keeper={keeper.state} onOpen={onOpen} />}
        <Now state={server?.state ?? null} />
        {server?.state && !server.state.kept && (
          <Notice icon={<TriangleAlert />}>
            Nothing runs beside this server that could start it again, so it cannot be restarted from here yet. Restart it on its machine once.
          </Notice>
        )}
      </div>
    </Gate>
  );
}

function Now({ state }: { state: ServerState | null }) {
  const none = '—';
  return (
    <Card>
      <CardHeader title="Now" description={state ? `Up for ${lasted(state.uptime_seconds)} · ${state.build ? `build ${state.build}` : `version ${state.version}`} · protocol ${state.protocol}` : 'The server is not running.'} />
      <CardBody>
        <dl className="grid grid-cols-2 gap-x-6 gap-y-5 sm:grid-cols-3">
          <Figure label="Players" quiet={!state}>
            {state ? (
              <>
                {state.players}
                <span className="text-fg-4"> / {state.max_players}</span>
              </>
            ) : (
              none
            )}
          </Figure>
          <Figure label="Answers a game in" quiet={state?.answer_ms == null}>
            {state?.answer_ms == null ? none : millis(state.answer_ms)}
          </Figure>
          <Figure label="Scripts, of one core" quiet={state?.script_share == null}>
            {state?.script_share == null ? none : percent(state.script_share)}
          </Figure>
          <Figure label="Memory" quiet={state?.memory_bytes == null}>
            {state?.memory_bytes == null ? none : bytes(state.memory_bytes)}
          </Figure>
          <Figure label="Resources running" quiet={!state}>
            {state ? state.resources : none}
          </Figure>
        </dl>
      </CardBody>
    </Card>
  );
}

function Notice({ icon, children, action, tone = 'warn' }: { icon: ReactNode; children: ReactNode; action?: ReactNode; tone?: 'warn' | 'bad' }) {
  const colours = tone === 'bad' ? 'border-bad/20 bg-bad/8 text-bad' : 'border-warn/20 bg-warn/8 text-warn';
  return (
    <div role="status" className={`flex flex-wrap items-center gap-x-4 gap-y-3 rounded-lg border px-4 py-3 text-body ${colours} [&_svg]:size-4 [&_svg]:shrink-0`}>
      {icon}
      <div className="min-w-0 flex-1 basis-60">{children}</div>
      {action}
    </div>
  );
}

/** Seconds left until `at` (Unix seconds), counted down. */
function useLeft(at: number): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  return Math.max(0, Math.round(at - now / 1000));
}

function PlannedNotice({ planned }: { planned: Planned }) {
  const { id, rights } = usePanel();
  const left = useLeft(planned.at);
  const cancel = useOrder(id, 'power.cancel', { done: 'It was called off.' });
  return (
    <Notice
      icon={<CalendarClock />}
      action={
        rights.includes('power') && (
          <Button size="sm" loading={cancel.isPending} onClick={() => cancel.mutate({})}>
            Call it off
          </Button>
        )
      }
    >
      <span className="tabular-nums">
        {planned.again ? 'Restarts' : 'Stops'} in {lasted(left)}
      </span>
      {planned.reason && <span className="text-fg-2"> · {planned.reason}</span>}
    </Notice>
  );
}

const DOWN: Record<KeeperState['phase'], string> = {
  running: 'The server’s process runs but does not answer. It may still be starting.',
  stopped: 'The server is stopped.',
  pausing: 'The server crashed. It is started again in a moment.',
  given_up: 'The server crashed too often in a short time and stays down.',
  not_started: 'The server did not start.',
};

function DownNotice({ keeper, onOpen }: { keeper: KeeperState; onOpen: (part: 'console' | 'settings') => void }) {
  const isBroken = keeper.phase === 'given_up' || keeper.phase === 'not_started';
  return (
    <Notice
      icon={<TriangleAlert />}
      tone={isBroken ? 'bad' : 'warn'}
      action={
        isBroken && (
          <div className="flex gap-2">
            <Button size="sm" onClick={() => onOpen('console')}>
              Read the log
            </Button>
            <Button size="sm" onClick={() => onOpen('settings')}>
              Settings
            </Button>
          </div>
        )
      }
    >
      {DOWN[keeper.phase]}
      {isBroken && keeper.code !== null && <span className="text-fg-3"> Exit code {keeper.code}.</span>}
    </Notice>
  );
}
