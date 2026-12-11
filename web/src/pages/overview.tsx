import NumberFlow from '@number-flow/react';
import { ArrowRight, Download, Globe, Package, Server } from 'lucide-react';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { Card, CardHeader } from '@/components/ui/card';
import { Skeleton } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { useAssets, useMe, usePublicStats, useServers, useSubscription } from '@/lib/queries';
import { useTitle } from '@/lib/use-title';
import { ServerRow } from './servers';

function Tile({ label, value, sub, to }: { label: string; value: number | undefined; sub: ReactNode; to: string }) {
  return (
    <Link to={to} className="group rounded-xl border border-line bg-surface p-5 transition-colors duration-150 hover:border-line-strong">
      <div className="text-[13px] text-muted">{label}</div>
      <div className="mt-2 text-3xl font-semibold tracking-tight">{value === undefined ? <Skeleton className="h-9 w-12" /> : <NumberFlow value={value} />}</div>
      <div className="mt-1 text-[13px] text-faint">{sub}</div>
    </Link>
  );
}

function Shortcut({ to, icon: Icon, title, text }: { to: string; icon: typeof Server; title: string; text: string }) {
  return (
    <Link to={to} className="group flex items-center gap-4 rounded-xl border border-line bg-surface p-4 transition-colors duration-150 hover:border-line-strong">
      <div className="grid size-10 place-items-center rounded-lg bg-raised text-muted transition-colors group-hover:text-accent">
        <Icon className="size-5" strokeWidth={1.75} />
      </div>
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium">{title}</div>
        <div className="truncate text-[13px] text-muted">{text}</div>
      </div>
      <ArrowRight className="size-4 text-faint transition-transform duration-200 ease-out group-hover:translate-x-0.5 group-hover:text-muted" />
    </Link>
  );
}

export function OverviewPage() {
  useTitle('');
  const { data: me } = useMe();
  const servers = useServers();
  const assets = useAssets();
  const sub = useSubscription();
  const network = usePublicStats();
  const online = servers.data?.filter((s) => s.online) ?? [];
  const players = online.reduce((n, s) => n + (s.players ?? 0), 0);

  return (
    <>
      <PageHeader title={`Hey, ${me?.nickname ?? ''}`} description="Your servers, assets and plan at a glance." />
      <div className="mb-8 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <Tile label="Servers online" value={servers.data ? online.length : undefined} sub={`of ${servers.data?.length ?? 0} · plan allows ${sub.data?.plan.max_servers ?? '∞'}`} to="/servers" />
        <Tile label="Players on your servers" value={servers.data ? players : undefined} sub="right now" to="/servers" />
        <Tile label="Protected assets" value={assets.data?.length} sub={`plan allows ${sub.data?.plan.max_assets ?? '∞'}`} to="/assets" />
        <Tile label="Players on LeonidaMP" value={network.data?.players} sub={`on ${network.data?.servers ?? 0} servers`} to="/browse" />
      </div>
      <div className="grid gap-6 lg:grid-cols-[1fr_20rem]">
        <Card className="overflow-hidden">
          <CardHeader title="Your servers" action={<Link to="/servers" className="text-[13px] text-muted hover:text-fg">All servers</Link>} />
          {servers.isPending ? (
            <div className="p-5">
              <Skeleton className="h-12 w-full" />
            </div>
          ) : servers.data?.length ? (
            <div className="divide-y divide-line">
              {servers.data.slice(0, 5).map((s) => (
                <ServerRow key={s.id} server={s} />
              ))}
            </div>
          ) : (
            <p className="px-5 py-6 text-sm text-muted">
              No servers yet. <Link to="/servers" className="text-accent hover:text-accent-strong">Create one</Link> to get a license key.
            </p>
          )}
        </Card>
        <div className="flex flex-col gap-3">
          <Shortcut to="/downloads" icon={Download} title="Get the launcher" text="Play, and keep builds up to date" />
          <Shortcut to="/assets" icon={Package} title="Protect a script" text="Obfuscated, encrypted, yours only" />
          <Shortcut to="/browse" icon={Globe} title="Browse servers" text="Everything online right now" />
        </div>
      </div>
    </>
  );
}
