// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { Download, Gamepad2, Hammer, MonitorDown, Server } from 'lucide-react';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { CopyButton } from '@/components/ui/copy';
import { Empty } from '@/components/ui/empty';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { api } from '@/lib/api';
import { bytes, date } from '@/lib/format';
import { useDownloads } from '@/lib/queries';
import type { Release } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

const order = ['release', 'beta', 'alpha', 'dev'] as const;
const tone = { release: 'ok', beta: 'accent', alpha: 'warn', dev: 'danger' } as const;
const systems = { windows: 'Windows', linux: 'Linux', macos: 'macOS', any: null } as const;
const blurb = {
  release: 'Stable. What most players should run.',
  beta: 'The next release, almost done.',
  alpha: 'Early builds of new work.',
  dev: 'Every change, for developers.',
};

/** The game client and the server are numbered builds (1, 2, 3, ...); the launcher keeps X.Y.Z. */
function versionLabel(version: string) {
  return /^\d+$/.test(version) ? `Build ${version}` : version;
}

function ReleaseCard({ r }: { r: Release }) {
  const get = useMutation({
    mutationFn: () => api.get<{ url: string }>(`/downloads/${r.id}`),
    onSuccess: ({ url }) => window.location.assign(url),
  });
  return (
    <Card className="flex flex-col p-5">
      <div className="flex items-center justify-between">
        <span className="flex items-center gap-1.5">
          <Badge tone={tone[r.channel]} className="capitalize">{r.channel}</Badge>
          {systems[r.platform] && <Badge>{systems[r.platform]}</Badge>}
        </span>
        <span className="text-caption text-fg-3">{date(r.published_at)}</span>
      </div>
      <div className="mt-4 font-mono text-lg font-semibold">{versionLabel(r.version)}</div>
      <p className="mt-1 text-secondary text-fg-3">{blurb[r.channel]}</p>
      {r.notes && <p className="mt-3 text-secondary whitespace-pre-line text-fg/80">{r.notes}</p>}
      <div className="mt-4 flex items-center gap-1 text-caption text-fg-4">
        <span className="min-w-0 flex-1 truncate font-mono">SHA-256 {r.sha256.slice(0, 16)}…</span>
        <CopyButton value={r.sha256} label="Copy SHA-256" />
      </div>
      <Button variant={r.channel === 'release' ? 'primary' : 'secondary'} className="mt-4" loading={get.isPending} onClick={() => get.mutate()}>
        <Download className="size-4" /> {r.file_name} · {bytes(r.size)}
      </Button>
    </Card>
  );
}

function Section({ title, icon: Icon, releases }: { title: string; icon: typeof Download; releases: Release[] }) {
  if (!releases.length) return null;
  const platforms = Object.keys(systems);
  const sorted = [...releases].sort(
    (a, b) => order.indexOf(a.channel) - order.indexOf(b.channel) || platforms.indexOf(a.platform) - platforms.indexOf(b.platform),
  );
  return (
    <section className="mb-10">
      <h2 className="mb-4 flex items-center gap-2 text-lead font-semibold">
        <Icon className="size-4 text-fg-3" /> {title}
      </h2>
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {sorted.map((r) => (
          <ReleaseCard key={r.id} r={r} />
        ))}
      </div>
    </section>
  );
}

export function DownloadsPage() {
  useTitle('Downloads');
  const downloads = useDownloads();
  const list = downloads.data ?? [];
  return (
    <>
      <PageHeader title="Downloads" description="The launcher keeps itself and the game builds up to date; download it once." />
      {downloads.isPending ? (
        <SkeletonRows />
      ) : list.length ? (
        <>
          <Section title="Launcher" icon={MonitorDown} releases={list.filter((r) => r.product === 'launcher')} />
          <Section title="Game builds" icon={Hammer} releases={list.filter((r) => r.product === 'build')} />
          <Section title="Game client" icon={Gamepad2} releases={list.filter((r) => r.product === 'client')} />
          <Section title="Dedicated server" icon={Server} releases={list.filter((r) => r.product === 'server')} />
        </>
      ) : (
        <Card>
          <Empty icon={Download} title="Nothing published yet">The first launcher release will appear here.</Empty>
        </Card>
      )}
    </>
  );
}
