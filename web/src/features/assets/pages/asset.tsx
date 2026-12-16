// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { toast } from 'sonner';
import { LiveDot } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Skeleton } from '@/ui/skeleton';
import { Checkbox } from '@/ui/switch';
import { useTitle } from '@/lib/use-title';
import { planKeys, useSubscription } from '@/features/plans';
import { useServers } from '@/features/servers';
import { assetKeys, assignServers, deleteAsset, useAsset, type AssetDetail } from '../api';
import { Dropzone } from '../components/dropzone';
import { VersionRow } from '../components/version-row';

export function AssetPage() {
  const { id = '' } = useParams();
  const asset = useAsset(id);
  useTitle(asset.data?.name ?? 'Asset');
  if (asset.isPending) return <Skeleton className="h-96 w-full" />;
  if (asset.isError || !asset.data) {
    return (
      <p className="text-fg-3">
        This asset does not exist or is not yours. <Link to="/assets" className="text-accent-fg">Back to assets</Link>
      </p>
    );
  }
  return <AssetView asset={asset.data} />;
}

function AssetView({ asset }: { asset: AssetDetail }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const servers = useServers();
  const subscription = useSubscription();
  const [selected, setSelected] = useState<string[]>(asset.server_ids);
  const [deleting, setDeleting] = useState(false);

  useEffect(() => setSelected(asset.server_ids), [asset.server_ids]);
  const dirty = [...selected].sort().join() !== [...asset.server_ids].sort().join();

  const assign = useMutation({
    mutationFn: () => assignServers(asset.id, selected),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: assetKeys.asset(asset.id) });
      queryClient.invalidateQueries({ queryKey: assetKeys.assets });
      toast.success('Servers updated. They pick it up on their next start.');
    },
  });
  const remove = useMutation({
    mutationFn: () => deleteAsset(asset.id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: assetKeys.assets });
      queryClient.invalidateQueries({ queryKey: planKeys.subscription });
      navigate('/assets');
    },
  });

  return (
    <>
      <Link to="/assets" className="mb-6 inline-flex items-center gap-1.5 pt-6 text-body text-fg-3 hover:text-fg lg:pt-0">
        <ArrowLeft className="size-4" /> Assets
      </Link>
      <div className="mb-8">
        <h1 className="font-mono text-2xl font-semibold tracking-tight break-words">{asset.name}</h1>
        {asset.description && <p className="mt-1.5 max-w-[680px] text-body text-fg-3">{asset.description}</p>}
      </div>

      {/* Two columns only where the page column has room for both (wide screens without the squeeze of both rails). */}
      <div className="@container">
        <div className="grid grid-cols-1 gap-6 @3xl:grid-cols-[minmax(0,1fr)_22rem]">
          <div className="flex flex-col gap-6">
            <Dropzone assetId={asset.id} maxBytes={subscription.data?.plan.max_asset_bytes ?? null} />
            <Card className="overflow-hidden">
              <CardHeader title="Versions" description="Servers get the newest version that isn't withdrawn. Withdraw a bad one to send them back to the one before. The last 10 are kept." />
              {asset.versions.length ? (
                <ul>
                  {asset.versions.map((version) => (
                    <VersionRow key={version.id} assetId={asset.id} version={version} live={version.version === asset.latest_version} />
                  ))}
                </ul>
              ) : (
                <CardBody>
                  <p className="text-secondary text-fg-3">Nothing uploaded yet.</p>
                </CardBody>
              )}
            </Card>
          </div>

          <div className="flex flex-col gap-6">
            <Card>
              <CardHeader title="Servers" description="Only these can download it." />
              <CardBody className="flex flex-col gap-1">
                {servers.data?.length ? (
                  servers.data.map((server) => (
                    <label key={server.id} className="flex cursor-pointer items-center gap-3 rounded-lg px-2 py-2 hover:bg-fill-1 pointer-coarse:min-h-11">
                      <Checkbox
                        label={server.name}
                        checked={selected.includes(server.id)}
                        onCheckedChange={(on) => setSelected((list) => (on ? [...list, server.id] : list.filter((serverId) => serverId !== server.id)))}
                      />
                      <span className="min-w-0 flex-1 truncate text-body">{server.name}</span>
                      <LiveDot live={server.online} />
                    </label>
                  ))
                ) : (
                  <p className="text-secondary text-fg-3">
                    <Link to="/servers" className="text-accent-fg">Create a server</Link> first.
                  </p>
                )}
                {!!servers.data?.length && (
                  <Button variant="primary" className="mt-3" disabled={!dirty} loading={assign.isPending} onClick={() => assign.mutate()}>
                    Save servers
                  </Button>
                )}
              </CardBody>
            </Card>
            <Card>
              <CardHeader title="Who gets it" />
              <CardBody className="flex flex-col gap-2 text-secondary leading-relaxed text-fg-3">
                <p>Only the servers you pick download this asset, and only while they run with their license. Each checks the package against its fingerprint before loading it.</p>
                <p className="text-fg-4">The files are kept as you uploaded them. Client scripts run on players' machines, so players can read those.</p>
              </CardBody>
            </Card>
            <Button variant="danger" onClick={() => setDeleting(true)}>
              <Trash2 className="size-4" /> Delete asset
            </Button>
          </div>
        </div>
      </div>

      <Confirm
        open={deleting}
        onOpenChange={setDeleting}
        title={`Delete ${asset.name}?`}
        description="Every version is deleted and your servers stop getting it. This cannot be undone."
        confirmLabel="Delete asset"
        loading={remove.isPending}
        onConfirm={() => remove.mutate()}
      />
    </>
  );
}
