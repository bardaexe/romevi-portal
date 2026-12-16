// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import NumberFlow from '@number-flow/react';
import { ChevronRight } from 'lucide-react';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { buttonClass } from '@/ui/button';
import { Group } from '@/ui/group';
import { Skeleton } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { useAssets } from '@/features/assets';
import { usePublicStats } from '@/features/browse';
import { useSubscription } from '@/features/plans';
import { ServerRow, useServers } from '@/features/servers';
import { useMe } from '@/features/session';

/** Servers the overview lists; the servers page has them all. */
const SERVERS_SHOWN = 5;

/**
 * One figure of the stats row, as the launcher's hero stats: a number over a small label. Phones
 * set the four in a two-by-two grid without the dividers, which would land mid-row once wrapped.
 */
function Stat({ value, label, of }: { value: number | undefined; label: string; of?: ReactNode }) {
  return (
    <div className="min-w-0 pr-4 sm:px-[22px] sm:first:pl-0 sm:last:pr-0">
      <div className="text-[20px] leading-[24px] font-semibold text-fg tabular-nums">
        {value === undefined ? <Skeleton className="h-6 w-10" /> : <NumberFlow value={value} />}
        {of !== undefined && value !== undefined && <span className="text-[14px] font-medium text-fg-4">{of}</span>}
      </div>
      <div className="mt-0.5 truncate text-[12.5px] text-fg-3">{label}</div>
    </div>
  );
}

function Shortcut({ to, title, text }: { to: string; title: string; text: string }) {
  return (
    <Link to={to} className="group flex min-h-16 items-center gap-6 px-4 py-3 transition-colors duration-150 hover:bg-fill-1">
      <div className="min-w-0 flex-1">
        <div className="text-body text-fg">{title}</div>
        <div className="mt-0.5 text-secondary text-fg-3">{text}</div>
      </div>
      <ChevronRight className="size-4 text-fg-4 transition-colors group-hover:text-fg-3" />
    </Link>
  );
}

export function OverviewPage() {
  useTitle('');
  const { data: me } = useMe();
  const servers = useServers();
  const assets = useAssets();
  const subscription = useSubscription();
  const network = usePublicStats();
  const online = servers.data?.filter((server) => server.online) ?? [];
  const players = online.reduce((total, server) => total + (server.players ?? 0), 0);
  const maxServers = subscription.data?.plan.max_servers;
  const maxAssets = subscription.data?.plan.max_assets;

  return (
    <>
      <PageHeader title={`Hey, ${me?.nickname ?? ''}`} description="Your servers, assets and plan at a glance." />
      <div className="mb-10 grid grid-cols-2 gap-y-4 sm:flex sm:flex-wrap sm:divide-x sm:divide-white/20">
        <Stat value={servers.data ? online.length : undefined} of={maxServers != null ? `/${maxServers}` : undefined} label="Servers online" />
        <Stat value={servers.data ? players : undefined} label="Players on your servers" />
        <Stat value={assets.data?.length} of={maxAssets != null ? `/${maxAssets}` : undefined} label="Protected assets" />
        <Stat value={network.data?.players} label={`On ROME VI · ${network.data?.servers ?? 0} servers`} />
      </div>
      <div className="grid grid-cols-1 gap-10 lg:grid-cols-[minmax(0,1fr)_300px]">
        <Group
          title="Your servers"
          action={
            <Link to="/servers" className={buttonClass({ variant: 'ghost', size: 'sm' })}>
              All servers
            </Link>
          }
        >
          {servers.isPending ? (
            <div className="p-4">
              <Skeleton className="h-12 w-full" />
            </div>
          ) : servers.data?.length ? (
            servers.data.slice(0, SERVERS_SHOWN).map((server) => <ServerRow key={server.id} server={server} />)
          ) : (
            <p className="px-4 py-5 text-body text-fg-3">
              No servers yet.{' '}
              <Link to="/servers" className="text-accent-fg hover:underline">
                Create one
              </Link>{' '}
              to get a license key.
            </p>
          )}
        </Group>
        <Group title="Shortcuts">
          <Shortcut to="/downloads" title="Get the launcher" text="Play, and keep builds up to date" />
          <Shortcut to="/assets" title="Upload a script" text="Only for the servers you pick" />
          <Shortcut to="/browse" title="Browse servers" text="Everything online right now" />
        </Group>
      </div>
    </>
  );
}
