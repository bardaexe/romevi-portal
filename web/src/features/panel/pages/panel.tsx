// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowLeft } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Link, useNavigate, useParams, useSearchParams } from 'react-router';
import { Badge, LiveDot } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Confirm } from '@/ui/dialog';
import { Skeleton } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { useTitle } from '@/lib/use-title';
import { useMe } from '@/features/session';
import { useOverview, useRemovePerson } from '../api';
import { BackupsPart } from '../components/backups';
import { ConfirmIdentity } from '../components/confirm-identity';
import { ConsolePart } from '../components/console';
import { LogPart } from '../components/log';
import { OverviewPart } from '../components/overview';
import { PeoplePart } from '../components/people';
import { PlayersPart } from '../components/players';
import { PowerButtons } from '../components/power';
import { ResourcesPart } from '../components/resources';
import { SettingsPart } from '../components/settings';
import { SetupPart } from '../components/setup';
import { StatisticsPart } from '../components/statistics';
import { WhitelistPart } from '../components/whitelist';
import { barrier, PanelServer } from '../context';
import type { Overview, Right } from '../types';

/** The panel's parts, in order. Those someone has no right to are left out. */
const PARTS = [
  ['overview', 'Overview', 'view'],
  ['players', 'Players', 'players'],
  ['whitelist', 'Whitelist', 'whitelist'],
  ['resources', 'Resources', 'resources'],
  ['console', 'Console', 'console'],
  ['settings', 'Settings', 'settings'],
  ['statistics', 'Statistics', 'view'],
  ['backups', 'Backups', 'backups'],
  ['setup', 'Set-up', 'setup'],
  ['people', 'People', 'owner'],
  ['log', 'Log', 'view'],
] as const satisfies readonly (readonly [string, string, Right | 'owner'])[];
type PartName = (typeof PARTS)[number][0];

export function PanelPage() {
  const { id = '' } = useParams();
  const overview = useOverview(id);
  useTitle(overview.data ? `${overview.data.name}: panel` : 'Server panel');
  if (overview.isPending) return <Skeleton className="mt-10 h-96 w-full" />;
  if (overview.isError && !overview.data) {
    return (
      <p className="pt-10 text-fg-3">
        This server does not exist, or nobody gave you its panel. <Link to="/servers" className="text-accent-fg">Back to servers</Link>
      </p>
    );
  }
  return (
    <PanelServer value={overview.data}>
      <Panel overview={overview.data} />
    </PanelServer>
  );
}

function Panel({ overview }: { overview: Overview }) {
  // In the query, not the path: the shell brings a new path in as a new page.
  const [query, setQuery] = useSearchParams();
  const parts = PARTS.filter(([, , right]) => (right === 'owner' ? overview.owner : overview.rights.includes(right)));
  const part = parts.find(([name]) => name === query.get('part'))?.[0] ?? 'overview';
  const open = (name: PartName, view?: string) => setQuery(name === 'overview' ? {} : { part: name, ...(view && { view }) });
  return (
    <>
      <Link to={overview.owner ? `/servers/${overview.id}` : '/servers'} className="mb-6 inline-flex items-center gap-1.5 pt-6 text-body text-fg-3 hover:text-fg lg:pt-0">
        <ArrowLeft className="size-4" /> {overview.owner ? 'The server’s page' : 'Servers'}
      </Link>
      <div className="mb-6 flex flex-wrap items-center justify-between gap-x-6 gap-y-4">
        <div className="flex min-w-0 items-center gap-3">
          <h1 className="min-w-0 font-display text-title font-semibold break-words">{overview.name}</h1>
          <State overview={overview} />
        </div>
        {barrier(overview, 'power', false) === null ? <PowerButtons /> : !overview.owner && <Leave overview={overview} />}
      </div>
      <Tabs parts={parts} part={part} onOpen={open} />
      {part === 'overview' && <OverviewPart onOpen={open} />}
      {part === 'players' && <PlayersPart />}
      {part === 'whitelist' && <WhitelistPart />}
      {part === 'resources' && <ResourcesPart />}
      {part === 'console' && <ConsolePart />}
      {part === 'settings' && <SettingsPart />}
      {part === 'statistics' && <StatisticsPart />}
      {part === 'backups' && <BackupsPart />}
      {part === 'setup' && <SetupPart />}
      {part === 'people' && <PeoplePart />}
      {part === 'log' && <LogPart />}
      <ConfirmIdentity />
    </>
  );
}

function State({ overview: { server, keeper } }: { overview: Overview }) {
  const words = server ? 'Running' : keeper ? 'Down' : 'Not connected';
  return (
    <Badge tone={server ? 'ok' : keeper ? 'danger' : 'neutral'}>
      <LiveDot live={!!server} /> {words}
    </Badge>
  );
}

/** The parts as a row that scrolls sideways on a phone. The change is at once: it is made many times a day. */
function Tabs({ parts, part, onOpen }: { parts: readonly (typeof PARTS)[number][]; part: PartName; onOpen: (name: PartName) => void }) {
  const row = useRef<HTMLElement>(null);
  useEffect(() => {
    const current = row.current?.querySelector<HTMLElement>('[aria-current]');
    if (row.current && current) row.current.scrollLeft = current.offsetLeft - (row.current.clientWidth - current.clientWidth) / 2;
  }, [part]);
  return (
    <nav ref={row} aria-label="Panel" className="relative mb-6 flex overflow-x-auto border-b border-line [scrollbar-width:none]">
      {parts.map(([name, label]) => (
        <button
          key={name}
          type="button"
          aria-current={name === part ? 'page' : undefined}
          onClick={() => onOpen(name)}
          className={classNames(
            'h-10 shrink-0 cursor-pointer border-b-2 px-2.5 text-body font-medium focus-visible:-outline-offset-2 pointer-coarse:h-12',
            name === part ? 'border-accent text-fg' : 'border-transparent text-fg-3 hover:text-fg',
          )}
        >
          {label}
        </button>
      ))}
    </nav>
  );
}

/** Someone who only helps gives their rights back. */
function Leave({ overview }: { overview: Overview }) {
  const { data: me } = useMe();
  const navigate = useNavigate();
  const [isAsking, setAsking] = useState(false);
  const leave = useRemovePerson(overview.id);
  if (!me) return null;
  return (
    <>
      <Button size="sm" variant="ghost" onClick={() => setAsking(true)}>
        Leave
      </Button>
      <Confirm
        open={isAsking}
        onOpenChange={setAsking}
        title={`Leave ${overview.name}?`}
        description="You can no longer open its panel until its owner adds you again."
        confirmLabel="Leave"
        loading={leave.isPending}
        onConfirm={() => leave.mutate(me.id, { onSuccess: () => navigate('/servers') })}
      />
    </>
  );
}
