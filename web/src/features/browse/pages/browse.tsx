// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { UserName } from '@romevi/social';
import NumberFlow from '@number-flow/react';
import { Globe, Search, Users } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Link } from 'react-router';
import { Virtuoso } from 'react-virtuoso';
import { Badge } from '@/ui/badge';
import { buttonClass } from '@/ui/button';
import { CopyButton } from '@/ui/copy';
import { Country } from '@/ui/country';
import { Empty } from '@/ui/empty';
import { Input } from '@/ui/input';
import { ServerIcon } from '@/ui/picture';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { classNames } from '@/lib/class-names';
import { countryName } from '@/lib/regions';
import { useHead } from '@/lib/use-title';
import { useMe } from '@/features/session';
import { PORTAL, PUBLIC_PAGES } from '../../../../shared/public-pages';
import { usePublicServers, type Listing } from '../api';

const INSTALL_GUIDE = 'https://docs.romevi.net/owners/install';
/** Tags a server's row shows. */
const ROW_TAGS = 3;
/** The most used tags offered as filters. */
const TAG_FILTERS = 12;

/** `visitor`: nobody is signed in, so the row names neither the owner's account nor the address. */
function Row({ server, visitor }: { server: Listing; visitor: boolean }) {
  const full = server.max_players > 0 ? server.players / server.max_players : 0;
  return (
    // The whole row opens the server's page; the copy button stays its own control above the link.
    // Phones: the address and its copy button move to a line of their own under the name, and the
    // player count sits at the end of the row, so the name keeps the width.
    <div className="group relative flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-line px-4 py-3.5 transition-colors duration-150 hover:bg-fill-1 sm:flex-nowrap sm:gap-y-0 sm:px-5">
      <Link to={`/browse/${server.id}`} className="absolute inset-0 focus-visible:-outline-offset-2" aria-label={server.name} />
      <ServerIcon name={server.name} url={server.icon_url} />
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate font-medium group-hover:text-fg">{server.name}</span>
          {/* The country by its flag alone; its name is in the tooltip and for screen readers. */}
          {server.region && <Country code={server.region} nameless className="shrink-0" />}
          {server.whitelisted && <Badge className="shrink-0">Whitelisted</Badge>}
        </div>
        <div className="mt-0.5 flex min-w-0 items-center gap-2 text-secondary whitespace-nowrap text-fg-3">
          {!visitor && (
            <span className="relative z-10 min-w-0 truncate">
              by <UserName user={server.owner_id}>{server.owner}</UserName>
            </span>
          )}
          {server.game_mode && (
            <span className={classNames('min-w-0 truncate', !visitor && 'hidden sm:inline')}>
              {!visitor && '· '}
              {server.game_mode}
            </span>
          )}
          {server.tags.slice(0, ROW_TAGS).map((tag) => (
            <span key={tag} className="hidden h-[18px] shrink-0 items-center rounded-[4px] border border-line-2 px-1.5 text-[11px] lg:inline-flex">
              {tag}
            </span>
          ))}
        </div>
      </div>
      <span className="tabular-nums flex shrink-0 items-center gap-1 text-secondary text-fg-2 sm:hidden">
        <Users className="size-3.5 text-fg-3" aria-hidden />
        {server.players}
        <span className="text-fg-4">/ {server.max_players}</span>
      </span>
      <div className="hidden w-28 shrink-0 sm:block">
        <div className="tabular-nums mb-1 flex items-center justify-end gap-1.5 text-body">
          <Users className="size-3.5 text-fg-3" />
          {server.players}
          <span className="text-fg-4">/ {server.max_players}</span>
        </div>
        <div className="h-1 overflow-hidden rounded-full bg-fill-2">
          <div className={classNames('h-full origin-left rounded-full', full >= 0.9 ? 'bg-warn' : 'bg-ok')} style={{ transform: `scaleX(${full})` }} />
        </div>
      </div>
      {!visitor && (
        <div className="basis-full pl-14 sm:basis-auto sm:shrink-0 sm:pl-0">
          <div className="relative z-10 inline-flex max-w-full items-center gap-1 rounded-lg border border-line bg-page py-0.5 pr-0.5 pl-2.5 align-top sm:flex">
            <code className="tabular-nums min-w-0 truncate font-mono text-caption text-fg-3">
              {server.address}:{server.port}
            </code>
            <CopyButton value={`${server.address}:${server.port}`} label="Copy address" />
          </div>
        </div>
      )}
    </div>
  );
}

/** No server is online: say what the list is and how a server gets on it. */
function NoServers() {
  return (
    <Empty
      icon={Globe}
      title="No servers online"
      action={
        <a href={INSTALL_GUIDE} className={buttonClass()}>
          How to host a server
        </a>
      }
    >
      Community servers for GTA VI appear here while they run. Anyone can host one, on Windows or Linux: make a server on the portal, put its license key into the server and start it.
    </Empty>
  );
}

export function BrowsePage() {
  useHead({ ...PUBLIC_PAGES.browse, address: PORTAL + PUBLIC_PAGES.browse.path });
  const visitor = !useMe().data;
  const list = usePublicServers();
  const [query, setQuery] = useState('');
  const [tag, setTag] = useState<string | null>(null);

  const servers = list.data?.servers;
  const tags = useMemo(() => {
    const counts = new Map<string, number>();
    for (const server of servers ?? []) for (const listedTag of server.tags) counts.set(listedTag, (counts.get(listedTag) ?? 0) + 1);
    return [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, TAG_FILTERS).map(([listedTag]) => listedTag);
  }, [servers]);
  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return (servers ?? []).filter(
      (server) =>
        (!tag || server.tags.includes(tag)) &&
        (!needle || server.name.toLowerCase().includes(needle) || (!visitor && server.owner.toLowerCase().includes(needle)) || server.description.toLowerCase().includes(needle) || (countryName(server.region) ?? '').toLowerCase().includes(needle)),
    );
  }, [servers, query, tag, visitor]);
  const players = (servers ?? []).reduce((total, server) => total + server.players, 0);

  return (
    <>
      <PageHeader
        title="Server list"
        description={
          visitor
            ? 'Community servers for GTA VI that are online now. Anyone can look; to play you need a free account, the ROME VI launcher and your own copy of GTA VI.'
            : 'Every listed server that is online now, as the launcher shows it.'
        }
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
          <Input className="pl-9" placeholder="Search servers" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search servers" />
        </div>
        {tags.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {tags.map((listedTag) => (
              <button
                key={listedTag}
                onClick={() => setTag(tag === listedTag ? null : listedTag)}
                className={classNames('pressable h-7 cursor-pointer rounded-md border px-2.5 text-caption pointer-coarse:h-9 pointer-coarse:px-3', tag === listedTag ? 'border-transparent bg-fill-4 text-fg' : 'border-line text-fg-3 hover:bg-fill-2 hover:text-fg')}
              >
                {listedTag}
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
          <Virtuoso useWindowScroll data={shown} computeItemKey={(_, server) => server.id} itemContent={(_, server) => <Row server={server} visitor={visitor} />} />
        ) : list.isError ? (
          <Empty icon={Globe} title="The list could not be loaded">
            It tries again by itself.
          </Empty>
        ) : servers?.length ? (
          <Empty icon={Globe} title="No match">
            Try another search or tag.
          </Empty>
        ) : (
          <NoServers />
        )}
      </div>
    </>
  );
}
