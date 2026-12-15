// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import NumberFlow from '@number-flow/react';
import { Globe, Search, Users } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Link } from 'react-router';
import { Virtuoso } from 'react-virtuoso';
import { UserName } from '@/components/users/user-name';
import { CopyButton } from '@/components/ui/copy';
import { Country } from '@/components/ui/country';
import { Empty } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { ServerIcon } from '@/components/ui/picture';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { cn } from '@/lib/cn';
import { usePublicServers } from '@/lib/queries';
import { countryName } from '@/lib/regions';
import type { Listing } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

function Row({ s }: { s: Listing }) {
  const full = s.max_players > 0 ? s.players / s.max_players : 0;
  return (
    // The whole row opens the server's page; the copy button stays its own control above the link.
    // Phones: the address and its copy button move to a line of their own under the name, and the
    // player count sits at the end of the row, so the name keeps the width.
    <div className="group relative flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-line px-4 py-3.5 transition-colors duration-150 hover:bg-fill-1 sm:flex-nowrap sm:gap-y-0 sm:px-5">
      <Link to={`/browse/${s.id}`} className="absolute inset-0 focus-visible:-outline-offset-2" aria-label={s.name} />
      <ServerIcon name={s.name} url={s.icon_url} />
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium group-hover:text-fg">{s.name}</span>
          {/* The country by its flag alone; its name is in the tooltip and for screen readers. */}
          {s.region && <Country code={s.region} nameless className="shrink-0" />}
        </div>
        <div className="mt-0.5 flex min-w-0 items-center gap-2 text-secondary whitespace-nowrap text-fg-3">
          <span className="relative z-10 min-w-0 truncate">
            by <UserName user={s.owner_id}>{s.owner}</UserName>
          </span>
          {s.game_mode && <span className="hidden min-w-0 truncate sm:inline">· {s.game_mode}</span>}
          {s.tags.slice(0, 3).map((t) => (
            <span key={t} className="hidden h-[18px] shrink-0 items-center rounded-[4px] border border-line-2 px-1.5 text-[11px] lg:inline-flex">
              {t}
            </span>
          ))}
        </div>
      </div>
      <span className="tabular-nums flex shrink-0 items-center gap-1 text-secondary text-fg-2 sm:hidden">
        <Users className="size-3.5 text-fg-3" aria-hidden />
        {s.players}
        <span className="text-fg-4">/ {s.max_players}</span>
      </span>
      <div className="hidden w-28 shrink-0 sm:block">
        <div className="tabular-nums mb-1 flex items-center justify-end gap-1.5 text-body">
          <Users className="size-3.5 text-fg-3" />
          {s.players}
          <span className="text-fg-4">/ {s.max_players}</span>
        </div>
        <div className="h-1 overflow-hidden rounded-full bg-fill-2">
          <div className={cn('h-full origin-left rounded-full', full >= 0.9 ? 'bg-warn' : 'bg-ok')} style={{ transform: `scaleX(${full})` }} />
        </div>
      </div>
      <div className="basis-full pl-14 sm:basis-auto sm:shrink-0 sm:pl-0">
        <div className="relative z-10 inline-flex max-w-full items-center gap-1 rounded-lg border border-line bg-page py-0.5 pr-0.5 pl-2.5 align-top sm:flex">
          <code className="tabular-nums min-w-0 truncate font-mono text-caption text-fg-3">
            {s.address}:{s.port}
          </code>
          <CopyButton value={`${s.address}:${s.port}`} label="Copy address" />
        </div>
      </div>
    </div>
  );
}

export function BrowsePage() {
  useTitle('Server list');
  const list = usePublicServers();
  const [q, setQ] = useState('');
  const [tag, setTag] = useState<string | null>(null);

  const servers = list.data?.servers;
  const tags = useMemo(() => {
    const counts = new Map<string, number>();
    for (const s of servers ?? []) for (const t of s.tags) counts.set(t, (counts.get(t) ?? 0) + 1);
    return [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12).map(([t]) => t);
  }, [servers]);
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return (servers ?? []).filter(
      (s) =>
        (!tag || s.tags.includes(tag)) &&
        (!needle || s.name.toLowerCase().includes(needle) || s.owner.toLowerCase().includes(needle) || s.description.toLowerCase().includes(needle) || (countryName(s.region) ?? '').toLowerCase().includes(needle)),
    );
  }, [servers, q, tag]);
  const players = (servers ?? []).reduce((n, s) => n + s.players, 0);

  return (
    <>
      <PageHeader
        title="Server list"
        description="Every listed server that is online now, as the launcher shows it."
        action={
          <div className="flex gap-6 sm:text-right">
            <div>
              <div className="text-caption text-fg-3">Servers</div>
              <NumberFlow className="text-xl font-semibold" value={servers?.length ?? 0} />
            </div>
            <div>
              <div className="text-caption text-fg-3">Players</div>
              <NumberFlow className="text-xl font-semibold" value={players} />
            </div>
          </div>
        }
      />
      <div className="mb-4 flex flex-col gap-3 lg:flex-row lg:items-center">
        <div className="relative max-w-sm flex-1 lg:min-w-56">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
          <Input className="pl-9" placeholder="Search servers" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search servers" />
        </div>
        {tags.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {tags.map((t) => (
              <button
                key={t}
                onClick={() => setTag(tag === t ? null : t)}
                className={cn('pressable h-7 cursor-pointer rounded-md border px-2.5 text-caption pointer-coarse:h-9 pointer-coarse:px-3', tag === t ? 'border-transparent bg-fill-4 text-fg' : 'border-line text-fg-3 hover:bg-fill-2 hover:text-fg')}
              >
                {t}
              </button>
            ))}
          </div>
        )}
      </div>
      <div className="overflow-hidden rounded-lg border border-line bg-fill-1">
        {list.isPending ? (
          <div className="p-5">
            <SkeletonRows rows={5} />
          </div>
        ) : shown.length ? (
          // Thousands of rows stay smooth: only the visible ones are rendered.
          <Virtuoso useWindowScroll data={shown} computeItemKey={(_, s) => s.id} itemContent={(_, s) => <Row s={s} />} />
        ) : (
          <Empty icon={Globe} title={servers?.length ? 'No match' : 'No servers online'}>
            {servers?.length ? 'Try another search or tag.' : 'Servers appear here while they run with a license key.'}
          </Empty>
        )}
      </div>
    </>
  );
}
