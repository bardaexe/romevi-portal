// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Plus, Server as ServerIcon } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Dialog } from '@/ui/dialog';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { useTitle } from '@/lib/use-title';
import { SharedServers } from '@/features/panel';
import { useMe } from '@/features/session';
import { quotaKeys } from '@/features/quotas';
import { createServer, serverKeys, useServers, type Server } from '../api';
import { LicenseDialog } from '../components/license-dialog';
import { ServerForm, useServerFields } from '../components/server-form';
import { ServerRow } from '../components/server-row';

export function ServersPage() {
  useTitle('Servers');
  const queryClient = useQueryClient();
  const { data: me } = useMe();
  const servers = useServers();
  const [open, setOpen] = useState(false);
  const [fields, setFields] = useServerFields();
  const [key, setKey] = useState<string | null>(null);

  const create = useMutation({
    mutationFn: () => createServer(fields),
    onSuccess: (result) => {
      queryClient.setQueryData<Server[]>(serverKeys.servers, (list) => [...(list ?? []), result.server]);
      queryClient.invalidateQueries({ queryKey: quotaKeys.quotas });
      setOpen(false);
      setFields({ name: '', listed: true });
      setKey(result.license_key);
    },
  });

  const trusted = !!me?.email_verified_at;
  const newButton = (
    <Button variant="primary" onClick={() => setOpen(true)} disabled={!trusted} title={trusted ? undefined : 'Confirm your email first'}>
      <Plus className="size-4" /> New server
    </Button>
  );

  return (
    <>
      <PageHeader title="Servers" description="Each server gets a license key. A key runs one server at a time, and its status shows here live." action={newButton} />
      {servers.isPending ? (
        <SkeletonRows />
      ) : servers.data?.length ? (
        <Card className="divide-y divide-line overflow-hidden">
          {servers.data.map((server) => (
            <ServerRow key={server.id} server={server} />
          ))}
        </Card>
      ) : (
        <Card>
          <Empty icon={ServerIcon} title="No servers yet" action={newButton}>
            Create one to get its license key, then start your ROME VI server with it.
          </Empty>
        </Card>
      )}

      <SharedServers />

      <Dialog
        open={open}
        onOpenChange={setOpen}
        title="New server"
        description="You get its license key next."
        footer={
          <>
            <Button variant="ghost" onClick={() => setOpen(false)}>Cancel</Button>
            <Button variant="primary" form="new-server" type="submit" loading={create.isPending} disabled={!fields.name.trim()}>
              Create server
            </Button>
          </>
        }
      >
        <form
          id="new-server"
          onSubmit={(e) => {
            e.preventDefault();
            create.mutate();
          }}
        >
          <ServerForm value={fields} onChange={setFields} />
        </form>
      </Dialog>
      <LicenseDialog licenseKey={key} onClose={() => setKey(null)} />
    </>
  );
}
