// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ArrowUpRight, KeyRound, Package, RotateCw, Trash2 } from 'lucide-react';
import { Link } from 'react-router';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { CodeLine } from '@/ui/copy';
import { ago, dateTime } from '@/lib/format';
import { useAssets } from '@/features/assets';
import { useMe, usesAssets } from '@/features/session';
import type { Server } from '../api';
import { PagePictures } from './server-page-form';

/** The server page's side column: pictures, license key, assets on it, how to run it, and deleting it. */
export function ServerSide({ server, onRotate, onDelete }: { server: Server; onRotate: () => void; onDelete: () => void }) {
  const { data: me } = useMe();
  const assets = useAssets();
  const assigned = assets.data?.filter((asset) => asset.server_ids.includes(server.id)) ?? [];
  return (
    <div className="flex flex-col gap-6">
      <Card>
        <CardHeader
          title="Pictures"
          action={
            server.listed ? (
              <Link to={`/browse/${server.id}`} className="inline-flex items-center gap-1 text-secondary text-fg-3 hover:text-fg pointer-coarse:-my-3.5 pointer-coarse:py-3.5">
                View <ArrowUpRight className="size-3.5" />
              </Link>
            ) : undefined
          }
        />
        <CardBody>
          <PagePictures server={server} />
          {!server.listed && <p className="mt-4 text-caption text-fg-3">An unlisted server has no public page.</p>}
        </CardBody>
      </Card>

      <Card>
        <CardHeader title="License key" description={`Rotated ${ago(server.license_rotated_at)}`} />
        <CardBody className="flex flex-col gap-4">
          <div className="flex items-center gap-2 rounded-lg border border-line bg-page px-3 py-2 font-mono text-secondary text-fg-3">
            <KeyRound className="size-3.5 shrink-0" /> {server.license_prefix}
          </div>
          <p className="text-secondary leading-relaxed text-fg-3">
            The full key was shown once, when it was made. Rotating makes a new one and stops the old one at once.
          </p>
          <Button onClick={onRotate}>
            <RotateCw className="size-4" /> Rotate key
          </Button>
        </CardBody>
      </Card>

      {usesAssets(me) && (
      <Card>
        <CardHeader title="Assets on this server" action={<Link to="/assets" className="text-secondary text-fg-3 hover:text-fg pointer-coarse:-my-3.5 pointer-coarse:py-3.5 pointer-coarse:inline-block">Manage</Link>} />
        <CardBody>
          {assigned.length ? (
            <ul className="flex flex-col gap-2">
              {assigned.map((asset) => (
                <li key={asset.id}>
                  <Link to={`/assets/${asset.id}`} className="flex min-w-0 items-center gap-2 text-body hover:text-accent-fg">
                    <Package className="size-4 shrink-0 text-fg-3" /> <span className="truncate">{asset.name}</span>
                    {asset.latest_version && <span className="shrink-0 text-caption text-fg-4">v{asset.latest_version}</span>}
                  </Link>
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-secondary text-fg-3">None yet. Assign assets from their page.</p>
          )}
        </CardBody>
      </Card>
      )}

      <Card>
        <CardHeader title="Running it" />
        <CardBody className="flex flex-col gap-3 text-secondary text-fg-3">
          <p>
            The key goes in <code className="font-mono text-fg">secrets.toml</code>, under <code className="font-mono text-fg">[server]</code>; the server
            reports itself and keeps the license while it runs.
          </p>
          <CodeLine value={`license_key = "${server.license_prefix.replace('…', '...')}"`} />
          <p>Created {dateTime(server.created_at)}.</p>
        </CardBody>
      </Card>

      <Button variant="danger" onClick={onDelete}>
        <Trash2 className="size-4" /> Delete server
      </Button>
    </div>
  );
}
