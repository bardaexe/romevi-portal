// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ChevronRight, Package, Plus, ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Dialog } from '@/components/ui/dialog';
import { Empty } from '@/components/ui/empty';
import { Field, Input, Textarea } from '@/components/ui/input';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { api } from '@/lib/api';
import { ago } from '@/lib/format';
import { keys, useAssets, useMe } from '@/lib/queries';
import type { Asset } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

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
    mutationFn: () => api.post<Asset>('/assets', { name, description }),
    onSuccess: (a) => {
      queryClient.invalidateQueries({ queryKey: keys.assets });
      queryClient.invalidateQueries({ queryKey: keys.subscription });
      navigate(`/assets/${a.id}`);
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
          {assets.data.map((a) => (
            <Link key={a.id} to={`/assets/${a.id}`} className="group flex items-center gap-4 px-5 py-4 transition-colors duration-150 hover:bg-fill-1">
              <div className="grid size-9 place-items-center rounded-lg border border-line bg-fill-2 text-fg-3">
                <Package className="size-4" />
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-center gap-2">
                  <span className="truncate font-mono text-[14px] font-medium">{a.name}</span>
                  {a.latest_version ? <Badge tone="accent">v{a.latest_version}</Badge> : <Badge>No upload yet</Badge>}
                </div>
                <div className="mt-0.5 truncate text-secondary text-fg-3">
                  {a.server_ids.length} server{a.server_ids.length === 1 ? '' : 's'} · updated {ago(a.updated_at)}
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
            {(p) => <Input {...p} className="font-mono" value={name} onChange={(e) => setName(e.target.value.toLowerCase())} maxLength={48} spellCheck={false} autoFocus />}
          </Field>
          <Field label="Description">{(p) => <Textarea {...p} value={description} onChange={(e) => setDescription(e.target.value)} maxLength={500} />}</Field>
        </form>
      </Dialog>
    </>
  );
}
