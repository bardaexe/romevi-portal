// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ReportDialog, UserName } from '@romevi/social';
import NumberFlow from '@number-flow/react';
import { ArrowLeft, Flag, Globe } from 'lucide-react';
import { useState } from 'react';
import { Link, useParams } from 'react-router';
import { Badge, LiveDot } from '@/ui/badge';
import { Button, buttonClass } from '@/ui/button';
import { Card } from '@/ui/card';
import { Country } from '@/ui/country';
import { Empty } from '@/ui/empty';
import { Picture, ServerIcon } from '@/ui/picture';
import { Skeleton } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { ago } from '@/lib/format';
import { countryName } from '@/lib/regions';
import { useHead } from '@/lib/use-title';
import { useMe } from '@/features/session';
import { PORTAL } from '../../../../shared/public-pages';
import { useServerPage, type ServerPage } from '../api';
import { ConnectButton, CopyLink } from '../components/connect';
import { DetailValue, Stat } from '../components/stats';

/*
 * A server's page, as its owner set it in Manage servers. Its banner loads only here, never in the list,
 * first (it is the top of the page); the icon is the server's logo, and its country a flag.
 * Everything the owner wrote is rendered as text; only http(s) details become links.
 */

/** The longest description search engines show. */
const DESCRIPTION_MAX = 160;

export function ServerPublicPage() {
  const { id = '' } = useParams();
  const page = useServerPage(id);
  const visitor = !useMe().data;
  useHead({
    title: `${page.data?.name ?? 'Server'} · ROME VI`,
    description: page.data?.description.replace(/\s+/g, ' ').trim().slice(0, DESCRIPTION_MAX),
    address: page.data && `${PORTAL}/browse/${page.data.id}`,
    // As api/server-page.ts: a page that says nothing stays out of search results.
    hidden: !page.isPending && !page.data?.description.trim(),
  });
  if (page.isPending) {
    return (
      <div className="pt-10">
        <Skeleton className="aspect-[5/1] w-full rounded-xl" />
        <Skeleton className="mt-6 h-8 w-64" />
        <Skeleton className="mt-8 h-48 w-full" />
      </div>
    );
  }
  if (!page.data) {
    return (
      <div>
        <Back />
        <Card>
          <Empty icon={Globe} title="Server not found" action={<Link to="/browse" className="text-body text-accent-fg hover:underline">Back to the server list</Link>}>
            It may be unlisted or deleted.
          </Empty>
        </Card>
      </div>
    );
  }
  return <View server={page.data} visitor={visitor} />;
}

function Back() {
  return (
    <Link to="/browse" className="mb-6 inline-flex items-center gap-1.5 pt-10 text-body text-fg-3 transition-colors duration-150 hover:text-fg">
      <ArrowLeft className="size-4" /> Server list
    </Link>
  );
}

/** `visitor`: nobody is signed in, so the owner's account is not named. */
function View({ server, visitor }: { server: ServerPage; visitor: boolean }) {
  const [reporting, setReporting] = useState(false);
  const country = countryName(server.region);
  const full = server.online && server.max_players ? (server.players ?? 0) / server.max_players : 0;

  return (
    <div>
      <Back />

      <div className={classNames('relative overflow-hidden rounded-xl border border-line bg-fill-1', server.banner_url ? 'aspect-[5/1] max-h-[300px] w-full' : 'h-24 sm:h-28')}>
        {server.banner_url ? (
          <Picture src={server.banner_url} width={1500} height={300} fetchPriority="high" className="size-full object-cover" />
        ) : (
          <div aria-hidden className="size-full bg-[radial-gradient(120%_140%_at_0%_0%,var(--color-accent-soft),transparent_60%)]" />
        )}
      </div>

      <div className="relative z-10 flex flex-col gap-4 px-1 sm:flex-row sm:items-end sm:px-6">
        <ServerIcon name={server.name} url={server.icon_url} size="xl" className="-mt-10 ring-4 ring-page sm:-mt-12" />
        <div className="min-w-0 flex-1 sm:pb-1">
          <h1 className="font-display text-title font-semibold tracking-[-0.02em] break-words text-fg">{server.name}</h1>
          <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1.5 text-secondary text-fg-3">
            <span className="inline-flex items-center gap-1.5">
              <LiveDot live={server.online} /> {server.online ? 'Online' : 'Offline'}
            </span>
            {!visitor && (
              <span>
                by <UserName user={server.owner_id}>{server.owner}</UserName>
              </span>
            )}
            {country && <Country code={server.region} />}
            {server.whitelisted && <Badge tone="warn">Whitelisted</Badge>}
            {server.tags.map((tag) => (
              <Badge key={tag}>{tag}</Badge>
            ))}
          </div>
        </div>
      </div>

      <div className="mt-8 grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1fr)_320px]">
        <div className="flex min-w-0 flex-col gap-6">
          <Card className="px-5 py-4">
            <h2 className="text-lead font-semibold text-fg">About</h2>
            {server.description ? (
              <p className="mt-2 max-w-[65ch] text-body whitespace-pre-line break-words text-fg-2">{server.description}</p>
            ) : (
              <p className="mt-2 text-body text-fg-4">The owner has not written a description.</p>
            )}
          </Card>

          {server.details.length > 0 && (
            <Card className="overflow-hidden">
              <h2 className="border-b border-line px-5 py-4 text-lead font-semibold text-fg">Details</h2>
              <dl className="divide-y divide-line">
                {server.details.map((detail, i) => (
                  <div key={`${detail.label}-${i}`} className="grid gap-1 px-5 py-3 sm:grid-cols-[180px_minmax(0,1fr)] sm:gap-4">
                    <dt className="truncate text-secondary text-fg-3">{detail.label}</dt>
                    <dd className="min-w-0 text-body break-words text-fg">
                      <DetailValue value={detail.value} />
                    </dd>
                  </div>
                ))}
              </dl>
            </Card>
          )}
        </div>

        {/* Phones and tablets: the actions and numbers come first, before the owner's text. */}
        <div className="order-first flex flex-col gap-6 lg:order-none">
          <Card className="flex flex-col gap-2 p-4">
            <ConnectButton server={server} />
            <div className="grid grid-cols-2 gap-2">
              <CopyLink id={server.id} />
              {visitor ? (
                <Link to={`/login?next=${encodeURIComponent(`/browse/${server.id}`)}`} className={buttonClass({ variant: 'ghost', className: 'text-fg-3' })}>
                  <Flag className="size-4" /> Report
                </Link>
              ) : (
                <Button variant="ghost" className="text-fg-3 hover:text-bad" onClick={() => setReporting(true)}>
                  <Flag className="size-4" /> Report
                </Button>
              )}
            </div>
            {visitor && (
              <p className="text-caption text-fg-3">
                To play you need a{' '}
                <Link to="/register" className="underline hover:text-fg">
                  free account
                </Link>
                , the{' '}
                <Link to="/downloads" className="underline hover:text-fg">
                  ROME VI launcher
                </Link>{' '}
                and your own copy of GTA VI.
              </p>
            )}
          </Card>

          <Card className="px-5 py-4">
            <dl className="grid grid-cols-2 gap-x-4 gap-y-5">
              <Stat label="Players" wide>
                {server.online ? (
                  <>
                    <div className="flex items-baseline gap-1">
                      <NumberFlow className="text-section font-semibold" value={server.players ?? 0} />
                      <span className="text-fg-4">/ {server.max_players}</span>
                    </div>
                    <div className="mt-2 h-1 overflow-hidden rounded-full bg-fill-2">
                      <div
                        className={classNames('h-full origin-left rounded-full transition-transform duration-300 ease-out', full >= 0.9 ? 'bg-warn' : 'bg-ok')}
                        style={{ transform: `scaleX(${full})` }}
                      />
                    </div>
                  </>
                ) : (
                  <span className="text-fg-3">Offline</span>
                )}
              </Stat>
              <Stat label="24-hour peak">{server.peak_24h}</Stat>
              <Stat label="Upvotes">{server.upvotes}</Stat>
              <Stat label="Region">{country ? <Country code={server.region} className="max-w-full align-top" /> : '—'}</Stat>
              <Stat label="Online">{server.online && server.online_since ? ago(server.online_since).replace(' ago', '') : '—'}</Stat>
            </dl>
          </Card>
        </div>
      </div>

      <ReportDialog target={reporting ? { kind: 'server', id: server.id, name: server.name } : null} onClose={() => setReporting(false)} />
    </div>
  );
}

