import NumberFlow from '@number-flow/react';
import { Globe, Search, Users } from 'lucide-react';
import { useMemo, useState } from 'react';
import { Virtuoso } from 'react-virtuoso';
import { CopyButton } from '@/components/ui/copy';
import { Empty } from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { cn } from '@/lib/cn';
import { usePublicServers } from '@/lib/queries';
import type { Listing } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

function Row({ s }: { s: Listing }) {
  const full = s.max_players > 0 ? s.players / s.max_players : 0;
  return (
    <div className="flex items-center gap-4 border-b border-line px-5 py-3.5">
      <div className="min-w-0 flex-1">
        <div className="truncate font-medium">{s.name}</div>
        <div className="mt-0.5 flex min-w-0 items-center gap-2 text-[13px] text-muted">
          <span className="truncate">by {s.owner}</span>
          {s.game_mode && <span className="hidden sm:inline">· {s.game_mode}</span>}
          {s.tags.slice(0, 3).map((t) => (
            <span key={t} className="hidden rounded bg-white/5 px-1.5 text-xs md:inline">
              {t}
            </span>
          ))}
        </div>
      </div>
      <div className="hidden w-28 sm:block">
        <div className="tabular mb-1 flex items-center justify-end gap-1.5 text-sm">
          <Users className="size-3.5 text-muted" />
          {s.players}
          <span className="text-faint">/ {s.max_players}</span>
        </div>
        <div className="h-1 overflow-hidden rounded-full bg-white/6">
          <div className={cn('h-full origin-left rounded-full', full >= 0.9 ? 'bg-warn' : 'bg-ok')} style={{ transform: `scaleX(${full})` }} />
        </div>
      </div>
      <div className="flex items-center gap-1 rounded-lg border border-line bg-bg py-0.5 pr-0.5 pl-2.5">
        <code className="tabular font-mono text-xs text-muted">
          {s.address}:{s.port}
        </code>
        <CopyButton value={`${s.address}:${s.port}`} label="Copy address" className="size-7" />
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
        (!needle || s.name.toLowerCase().includes(needle) || s.owner.toLowerCase().includes(needle) || s.description.toLowerCase().includes(needle)),
    );
  }, [servers, q, tag]);
  const players = (servers ?? []).reduce((n, s) => n + s.players, 0);

  return (
    <>
      <PageHeader
        title="Server list"
        description="Every listed server that is online now, as the launcher shows it."
        action={
          <div className="flex gap-6 text-right">
            <div>
              <div className="text-xs text-muted">Servers</div>
              <NumberFlow className="text-xl font-semibold" value={servers?.length ?? 0} />
            </div>
            <div>
              <div className="text-xs text-muted">Players</div>
              <NumberFlow className="text-xl font-semibold" value={players} />
            </div>
          </div>
        }
      />
      <div className="mb-4 flex flex-col gap-3 sm:flex-row sm:items-center">
        <div className="relative max-w-sm flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-faint" />
          <Input className="pl-9" placeholder="Search servers" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search servers" />
        </div>
        {tags.length > 0 && (
          <div className="flex flex-wrap gap-1.5">
            {tags.map((t) => (
              <button
                key={t}
                onClick={() => setTag(tag === t ? null : t)}
                className={cn('pressable h-7 rounded-md px-2.5 text-xs', tag === t ? 'bg-accent-soft text-accent' : 'bg-white/5 text-muted hover:text-fg')}
              >
                {t}
              </button>
            ))}
          </div>
        )}
      </div>
      <div className="overflow-hidden rounded-xl border border-line bg-surface">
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
