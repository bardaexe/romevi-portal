// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ChevronRight, Package, Plus, ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Dialog } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { Field, Input, Textarea } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { ago } from '@/lib/format';
import { useTitle } from '@/lib/use-title';
import { useMe } from '@/features/session';
import { planKeys } from '@/features/plans';
import { assetKeys, createAsset, useAssets } from '../api';

export function AssetsPage() {
  useTitle('Assets');
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const { data: me } = useMe();
  const assets = useAssets();
  const [open, setOpen] = useState(false);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const nameError = name && !/^[a-z0-9_-]{1,48}$/.test(name) ? 'Lowercase letters, digits, dashes and underscores.' : null;

  const create = useMutation({
    mutationFn: () => createAsset(name, description),
    onSuccess: (asset) => {
      queryClient.invalidateQueries({ queryKey: assetKeys.assets });
      queryClient.invalidateQueries({ queryKey: planKeys.subscription });
      navigate(`/assets/${asset.id}`);
    },
  });

  const trusted = !!me?.email_verified_at;
  const newButton = (
    <Button variant="primary" onClick={() => setOpen(true)} disabled={!trusted}>
      <Plus className="size-4" /> New asset
    </Button>
  );

  return (
    <>
      <PageHeader
        title="Assets"
        description="Upload a resource and only the servers you pick download it, while they run with their license."
        action={newButton}
      />
      {assets.isPending ? (
        <SkeletonRows />
      ) : assets.data?.length ? (
        <Card className="divide-y divide-line overflow-hidden">
          {assets.data.map((asset) => (
            <Link key={asset.id} to={`/assets/${asset.id}`} className="group flex items-center gap-4 px-5 py-4 transition-colors duration-150 hover:bg-fill-1">
              <div className="grid size-9 place-items-center rounded-lg border border-line bg-fill-2 text-fg-3">
                <Package className="size-4" />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="truncate font-mono text-[14px] font-medium">{asset.name}</span>
                  {asset.latest_version ? <Badge tone="accent">v{asset.latest_version}</Badge> : <Badge>No upload yet</Badge>}
                </div>
                <div className="mt-0.5 truncate text-secondary text-fg-3">
                  {asset.server_ids.length} server{asset.server_ids.length === 1 ? '' : 's'} · updated {ago(asset.updated_at)}
                </div>
              </div>
              <ChevronRight className="size-4 text-fg-4 transition-colors group-hover:text-fg-3" />
            </Link>
          ))}
        </Card>
      ) : (
        <Card>
          <Empty icon={ShieldCheck} title="Protect your first script" action={newButton}>
            Create an asset, upload the resource as a zip, and choose which of your servers may run it.
          </Empty>
        </Card>
      )}

      <Dialog
        open={open}
        onOpenChange={setOpen}
        title="New asset"
        description="The name is the resource name your server will ensure."
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>Cancel</Button>
            <Button variant="primary" type="submit" form="new-asset" loading={create.isPending} disabled={!name || !!nameError}>
              Create asset
            </Button>
          </>
        }
      >
        <form
          id="new-asset"
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault();
            create.mutate();
          }}
        >
          <Field label="Resource name" error={nameError} hint="For example bank-heist.">
            {(props) => <Input {...props} className="font-mono" value={name} onChange={(e) => setName(e.target.value.toLowerCase())} maxLength={48} spellCheck={false} autoFocus />}
          </Field>
          <Field label="Description">{(props) => <Textarea {...props} value={description} onChange={(e) => setDescription(e.target.value)} maxLength={500} />}</Field>
        </form>
      </Dialog>
    </>
  );
}
