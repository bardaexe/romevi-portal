// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ChevronRight, Plus, Server as ServerIcon, Users } from 'lucide-react';
import { useState } from 'react';
import { Link } from 'react-router';
import { LicenseDialog } from '@/components/license-dialog';
import { ServerForm, useServerFields } from '@/components/server-form';
import { Badge, LiveDot } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Dialog } from '@/components/ui/dialog';
import { Empty } from '@/components/ui/empty';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { api } from '@/lib/api';
import { ago } from '@/lib/format';
import { keys, useMe, useServers } from '@/lib/queries';
import { reach } from '@/lib/reachable';
import type { Server, WithLicense } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

export function ServerRow({ server }: { server: Server }) {
  return (
    <Link to={`/servers/${server.id}`} className="group flex items-center gap-4 px-5 py-4 transition-colors duration-150 hover:bg-fill-1">
      <LiveDot live={server.online} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{server.name}</span>
          {reach(server) === 'unreachable' && <Badge tone="warn">Not reachable</Badge>}
          {!server.listed && <Badge>Unlisted</Badge>}
        </div>
        <div className="mt-0.5 truncate text-secondary text-fg-3">
          {server.online ? (
            <span className="tabular-nums">
              {server.address}:{server.port} · {server.game_mode || 'game'} · up {ago(server.started_at).replace(' ago', '')}
            </span>
          ) : (
            <>Offline · key {server.license_prefix}</>
          )}
        </div>
      </div>
      {server.online && (
        <span className="tabular-nums hidden items-center gap-1.5 text-body text-fg-3 sm:flex">
          <Users className="size-3.5" />
          {server.players}/{server.max_players}
        </span>
      )}
      <ChevronRight className="size-4 text-fg-4 transition-colors group-hover:text-fg-3" />
    </Link>
  );
}

export function ServersPage() {
  useTitle('Servers');
  const queryClient = useQueryClient();
  const { data: me } = useMe();
  const servers = useServers();
  const [open, setOpen] = useState(false);
  const [fields, setFields] = useServerFields();
  const [key, setKey] = useState<string | null>(null);

  const create = useMutation({
    mutationFn: () => api.post<WithLicense>('/servers', fields),
    onSuccess: (r) => {
      queryClient.setQueryData<Server[]>(keys.servers, (list) => [...(list ?? []), r.server]);
      queryClient.invalidateQueries({ queryKey: keys.subscription });
      setOpen(false);
      setFields({ name: '', listed: true });
      setKey(r.license_key);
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
          {servers.data.map((s) => (
            <ServerRow key={s.id} server={s} />
          ))}
        </Card>
      ) : (
        <Card>
          <Empty icon={ServerIcon} title="No servers yet" action={newButton}>
            Create one to get its license key, then start your ROME VI server with it.
          </Empty>
        </Card>
      )}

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
