// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { CalendarClock, TriangleAlert } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { classNames } from '@/lib/class-names';
import { ago, bytes } from '@/lib/format';
import { useAnswer, useOrder } from '../api';
import { barrier, usePanel } from '../context';
import { iso, lasted, millis, percent } from '../format';
import type { Backups, KeeperState, Planned, ServerState } from '../types';
import { Figure } from './controls';
import { Gate } from './gate';
import { Glance, type Open } from './glance';
import { Hint, RESPONSE_TIME, SCRIPT_LOAD } from './hint';

export function OverviewPart({ onOpen }: { onOpen: Open }) {
  const { server, keeper } = usePanel();
  return (
    <div className="flex flex-col gap-4">
      <Gate right="view">
        {server?.state?.restart && <PlannedNotice planned={server.state.restart} />}
        {!server && keeper?.state && <DownNotice keeper={keeper.state} onOpen={onOpen} />}
        {server?.state && <Now state={server.state} onOpen={onOpen} />}
        {server?.state && !server.state.kept && (
          <Notice icon={<TriangleAlert />}>
            Nothing runs beside this server that could start it again, so it cannot be restarted from here yet. Restart it on its machine once.
          </Notice>
        )}
      </Gate>
      <Glance onOpen={onOpen} />
    </div>
  );
}

const BACKUPS_REFRESH_MS = 60_000;
/** With more figures than this, four stand in a row instead of three. */
const FIGURES_BY_THREE = 6;
const soon = new Intl.DateTimeFormat('en', { weekday: 'short', hour: '2-digit', minute: '2-digit', hour12: false });

/** The figures of the running server. One it cannot tell is left out. */
function Now({ state, onOpen }: { state: ServerState; onOpen: Open }) {
  const panel = usePanel();
  const canSee = state.has.includes('backups') && barrier(panel, 'backups', true) === null;
  const { data: copies } = useAnswer<Backups>(panel.id, 'backups.list', {}, { every: BACKUPS_REFRESH_MS, enabled: canSee });
  const newest = copies && Math.max(...copies.backups.map((backup) => backup.made), 0);
  const figures: [string, ReactNode, string?][] = [
    [
      'Players',
      <>
        {state.players}
        <span className="text-fg-4"> / {state.max_players}</span>
      </>,
    ],
  ];
  if (state.answer_ms !== null) figures.push([RESPONSE_TIME.title, millis(state.answer_ms), RESPONSE_TIME.hint]);
  if (state.script_share !== null) figures.push([SCRIPT_LOAD.title, percent(state.script_share), SCRIPT_LOAD.hint]);
  if (state.memory_bytes !== null) figures.push(['Memory', bytes(state.memory_bytes)]);
  figures.push(['Resources running', state.resources]);
  // One on its way has its own notice.
  if (state.next_restart !== null && !state.restart) figures.push(['Next restart', soon.format(state.next_restart * 1000)]);
  if (newest !== undefined) figures.push(['Last backup', newest ? ago(iso(newest)) : <span className="text-warn">None yet</span>]);
  return (
    <>
      <Card>
        <CardHeader title="Now" description={`Up for ${lasted(state.uptime_seconds)} · ${state.build ? `build ${state.build}` : `version ${state.version}`} · protocol ${state.protocol}`} />
        <CardBody>
          <dl className={classNames('grid grid-cols-2 gap-x-4 gap-y-5 sm:gap-x-6', figures.length > FIGURES_BY_THREE ? 'sm:grid-cols-4' : 'sm:grid-cols-3')}>
            {figures.map(([title, value, hint]) => (
              <Figure
                key={title}
                label={
                  <span className="whitespace-nowrap">
                    {title} {hint && <Hint about={title}>{hint}</Hint>}
                  </span>
                }
              >
                {value}
              </Figure>
            ))}
          </dl>
        </CardBody>
      </Card>
      {copies?.state.last?.error && (
        <Notice
          icon={<TriangleAlert />}
          tone="bad"
          action={
            <Button size="sm" onClick={() => onOpen('backups')}>
              Backups
            </Button>
          }
        >
          The last backup failed: {copies.state.last.error}
        </Notice>
      )}
    </>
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

function DownNotice({ keeper, onOpen }: { keeper: KeeperState; onOpen: Open }) {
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
