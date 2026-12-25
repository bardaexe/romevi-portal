// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { Download, Gamepad2, Hammer, MonitorDown, Puzzle, Server } from 'lucide-react';
import { Badge } from '@/ui/badge';
import { Button, buttonClass } from '@/ui/button';
import { Card } from '@/ui/card';
import { CopyButton } from '@/ui/copy';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { bytes, date } from '@/lib/format';
import { useTitle } from '@/lib/use-title';
import { downloadLink, FIRST_DLL, MOD_GUIDE, useDownloads, type Release } from '../api';

const order = ['release', 'dev'] as const;
const tone = { release: 'ok', dev: 'danger' } as const;
const systems = { windows: 'Windows', linux: 'Linux', any: null } as const;
const blurb = {
  release: 'Stable. What most players should run.',
  dev: 'Every change, for developers.',
};

/** The server's builds are numbered (1, 2, 3, ...); the game client and the launcher are X.Y.Z. */
function versionLabel(version: string) {
  return /^\d+$/.test(version) ? `Build ${version}` : version;
}

/** Release notes: a line in `**` is a heading, any other stands as it is written. */
function Notes({ text }: { text: string }) {
  return (
    <div className="mt-3 text-secondary whitespace-pre-line text-fg/80">
      {text.split('\n').map((line, at) => {
        const heading = /^\*\*(.+)\*\*$/.exec(line.trim());
        // The lines never change places.
        return heading ? <strong key={at} className="block font-semibold text-fg">{heading[1]}</strong> : <span key={at} className="block min-h-[0.5em] break-words">{line}</span>;
      })}
    </div>
  );
}

/** ROME VI as a mod: the one file a player puts in their game runtime's mods folder. */
function ModSection({ release }: { release: Release | undefined }) {
  if (!release) return null;
  return (
    <section className="mb-10">
      <h2 className="mb-4 flex items-center gap-2 text-lead font-semibold">
        <Puzzle className="size-4 text-fg-3" /> For your game runtime
      </h2>
      <Card className="flex flex-col items-start gap-4 p-5 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="font-mono text-lg font-semibold">{release.version}</div>
          <p className="mt-1 text-secondary text-fg-3">
            One file for the mods folder of VODKA, VIctory Bogdy, larp-more-better or LarpCity. It downloads the rest and keeps ROME VI up to date.{' '}
            <a className="underline" href={MOD_GUIDE}>
              How to install it
            </a>
          </p>
        </div>
        <a href={FIRST_DLL} download className={buttonClass({ variant: 'primary' })}>
          <Download className="size-4" /> romevi.dll
        </a>
      </Card>
    </section>
  );
}

function ReleaseCard({ release }: { release: Release }) {
  const get = useMutation({
    mutationFn: () => downloadLink(release.id),
    onSuccess: ({ url }) => window.location.assign(url),
  });
  return (
    <Card className="flex flex-col p-5">
      <div className="flex items-center justify-between">
        <span className="flex items-center gap-1.5">
          <Badge tone={tone[release.channel]} className="capitalize">{release.channel}</Badge>
          {systems[release.platform] && <Badge>{systems[release.platform]}</Badge>}
        </span>
        <span className="text-caption text-fg-3">{date(release.published_at)}</span>
      </div>
      <div className="mt-4 font-mono text-lg font-semibold">{versionLabel(release.version)}</div>
      <p className="mt-1 text-secondary text-fg-3">{blurb[release.channel]}</p>
      {release.notes && <Notes text={release.notes} />}
      <div className="mt-4 flex items-center gap-1 text-caption text-fg-4">
        <span className="min-w-0 flex-1 truncate font-mono">SHA-256 {release.sha256.slice(0, 16)}…</span>
        <CopyButton value={release.sha256} label="Copy SHA-256" />
      </div>
      <Button variant={release.channel === 'release' ? 'primary' : 'secondary'} className="mt-4" loading={get.isPending} onClick={() => get.mutate()}>
        <Download className="size-4" /> {release.file_name} · {bytes(release.size)}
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
        {sorted.map((release) => (
          <ReleaseCard key={release.id} release={release} />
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
          <Section title="Launcher" icon={MonitorDown} releases={list.filter((release) => release.product === 'launcher')} />
          <ModSection release={list.find((release) => release.product === 'mod' && release.channel === 'release')} />
          <Section title="Game builds" icon={Hammer} releases={list.filter((release) => release.product === 'build')} />
          <Section title="Game client" icon={Gamepad2} releases={list.filter((release) => release.product === 'client')} />
          <Section title="Dedicated server" icon={Server} releases={list.filter((release) => release.product === 'server')} />
        </>
      ) : (
        <Card>
          <Empty icon={Download} title="Nothing published yet">The first launcher release will appear here.</Empty>
        </Card>
      )}
    </>
  );
}
