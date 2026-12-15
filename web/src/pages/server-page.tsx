// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { UserName } from '@/components/users/user-name';
import NumberFlow from '@number-flow/react';
import { ArrowLeft, ArrowUpRight, Check, Flag, Globe, Link2, Play } from 'lucide-react';
import { useEffect, useState, type ReactNode } from 'react';
import { Link, useParams } from 'react-router';
import { toast } from 'sonner';
import { ReportDialog } from '@/components/report-dialog';
import { Badge, LiveDot } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Country } from '@/components/ui/country';
import { Empty } from '@/components/ui/empty';
import { Picture, ServerIcon } from '@/components/ui/picture';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/cn';
import { ago } from '@/lib/format';
import { useServerPage } from '@/lib/queries';
import { countryName, webLink } from '@/lib/regions';
import type { ServerPage as Page } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

/*
 * A server's page, as its owner set it in Manage servers. Its banner loads only here, never in the list,
 * first (it is the top of the page); the icon is the server's logo, and its country a flag.
 * Everything the owner wrote is rendered as text; only http(s) details become links.
 */

export function ServerPublicPage() {
  const { id = '' } = useParams();
  const page = useServerPage(id);
  useTitle(page.data?.name ?? 'Server');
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
  return <View server={page.data} />;
}

function Back() {
  return (
    <Link to="/browse" className="mb-6 inline-flex items-center gap-1.5 pt-10 text-body text-fg-3 transition-colors duration-150 hover:text-fg">
      <ArrowLeft className="size-4" /> Server list
    </Link>
  );
}

function View({ server }: { server: Page }) {
  const [reporting, setReporting] = useState(false);
  const country = countryName(server.region);
  const full = server.online && server.max_players ? (server.players ?? 0) / server.max_players : 0;

  return (
    <div>
      <Back />

      <div className={cn('relative overflow-hidden rounded-xl border border-line bg-fill-1', server.banner_url ? 'aspect-[5/1] max-h-[300px] w-full' : 'h-24 sm:h-28')}>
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
            <span>
              by <UserName user={server.owner_id}>{server.owner}</UserName>
            </span>
            {country && <Country code={server.region} />}
            {server.tags.map((t) => (
              <Badge key={t}>{t}</Badge>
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
                {server.details.map((d, i) => (
                  <div key={`${d.label}-${i}`} className="grid gap-1 px-5 py-3 sm:grid-cols-[180px_minmax(0,1fr)] sm:gap-4">
                    <dt className="truncate text-secondary text-fg-3">{d.label}</dt>
                    <dd className="min-w-0 text-body break-words text-fg">
                      <DetailValue value={d.value} />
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
              <Button variant="ghost" className="text-fg-3 hover:text-bad" onClick={() => setReporting(true)}>
                <Flag className="size-4" /> Report
              </Button>
            </div>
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
                        className={cn('h-full origin-left rounded-full transition-transform duration-300 ease-out', full >= 0.9 ? 'bg-warn' : 'bg-ok')}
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

function Stat({ label, children, wide }: { label: string; children: ReactNode; wide?: boolean }) {
  return (
    <div className={cn('min-w-0', wide && 'col-span-2')}>
      <dt className="text-caption text-fg-3">{label}</dt>
      <dd className="tabular-nums mt-1 truncate text-body text-fg">{children}</dd>
    </div>
  );
}

/** A web address becomes a link that leaves the portal; anything else stays text. */
function DetailValue({ value }: { value: string }) {
  const href = webLink(value);
  if (!href) return <>{value}</>;
  return (
    <a href={href} target="_blank" rel="noopener noreferrer nofollow ugc" className="inline-flex max-w-full items-center gap-1 text-accent-fg hover:underline">
      <span className="truncate">{value}</span>
      <ArrowUpRight className="size-3.5 shrink-0" aria-hidden />
    </a>
  );
}

/**
 * Opens the server in the ROME VI launcher (`romevi://connect/<server id>`). If nothing takes the
 * link (no launcher installed), the page is still in front a moment later: say where to get it.
 */
function ConnectButton({ server }: { server: Page }) {
  return (
    <Button
      variant="primary"
      size="lg"
      className="w-full"
      disabled={!server.online}
      onClick={() => {
        let left = false;
        const away = () => {
          left = true;
        };
        window.addEventListener('blur', away, { once: true });
        window.location.href = `romevi://connect/${encodeURIComponent(server.id)}`;
        window.setTimeout(() => {
          window.removeEventListener('blur', away);
          if (!left && document.visibilityState === 'visible') {
            toast('Did the launcher not open?', {
              description: 'Connecting needs the ROME VI launcher on this computer.',
              action: { label: 'Get it', onClick: () => window.location.assign('/downloads') },
            });
          }
        }, 1500);
      }}
    >
      <Play className="size-[18px] fill-current" /> {server.online ? 'Connect' : 'Offline'}
    </Button>
  );
}

function CopyLink({ id }: { id: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1600);
    return () => clearTimeout(t);
  }, [copied]);
  return (
    <Button
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(`${window.location.origin}/browse/${id}`);
          setCopied(true);
        } catch {
          toast.error('Copying failed. Copy the address from the address bar.');
        }
      }}
    >
      {/* Cross-fade with a slight blur, like the portal's other copy buttons. */}
      <span className="relative size-4">
        <Link2 className={cn('absolute inset-0 size-4 transition-[opacity,filter,scale] duration-200 ease-out', copied && 'scale-75 opacity-0 blur-[2px]')} />
        <Check className={cn('absolute inset-0 size-4 text-ok transition-[opacity,filter,scale] duration-200 ease-out', !copied && 'scale-75 opacity-0 blur-[2px]')} />
      </span>
      {copied ? 'Copied' : 'Copy URL'}
    </Button>
  );
}
