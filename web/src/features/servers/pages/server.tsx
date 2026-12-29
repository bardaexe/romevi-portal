// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, SlidersHorizontal } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { toast } from 'sonner';
import { Badge, LiveDot } from '@/ui/badge';
import { Button, buttonClass } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Field, Input } from '@/ui/input';
import { Skeleton } from '@/ui/skeleton';
import { classNames } from '@/lib/class-names';
import { useTitle } from '@/lib/use-title';
import { quotaKeys } from '@/features/quotas';
import { deleteServer, rotateLicense, saveServer, serverKeys, useServer, type Server } from '../api';
import { LicenseDialog } from '../components/license-dialog';
import { ServerForm, useServerFields } from '../components/server-form';
import { PageForm, pageError, pageFields, pagePatch, samePage } from '../components/server-page-form';
import { ServerSide } from '../components/server-side';
import { StatusCard } from '../components/status-card';
import { reach } from '../reach';

export function ServerPage() {
  const { id = '' } = useParams();
  const server = useServer(id);
  useTitle(server.data?.name ?? 'Server');
  if (server.isPending) return <Skeleton className="h-96 w-full" />;
  if (server.isError || !server.data) {
    return (
      <p className="text-fg-3">
        This server does not exist or is not yours. <Link to="/servers" className="text-accent-fg">Back to servers</Link>
      </p>
    );
  }
  return <ServerView server={server.data} />;
}

function ServerView({ server }: { server: Server }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [fields, setFields] = useServerFields({ name: server.name, listed: server.listed });
  const [page, setPage] = useState(() => pageFields(server));
  const [key, setKey] = useState<string | null>(null);
  const [rotating, setRotating] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [confirmName, setConfirmName] = useState('');

  useEffect(() => {
    setFields({ name: server.name, listed: server.listed });
  }, [server.id, server.name, server.listed, setFields]);
  // Saved fields come back as the server holds them (trimmed, tags lower-case).
  const savedPage = JSON.stringify(pagePatch(pageFields(server)));
  useEffect(() => {
    setPage(pageFields(server));
  }, [server.id, savedPage]);

  const dirty = fields.name !== server.name || fields.listed !== server.listed || !samePage(page, pageFields(server));
  const invalid = pageError(page);

  const save = useMutation({
    mutationFn: () => saveServer(server.id, { ...fields, ...pagePatch(page) }),
    onSuccess: (updated) => {
      queryClient.setQueryData(serverKeys.server(updated.id), updated);
      queryClient.invalidateQueries({ queryKey: serverKeys.servers });
      toast.success('Saved.');
    },
  });
  const rotate = useMutation({
    mutationFn: () => rotateLicense(server.id),
    onSuccess: (result) => {
      queryClient.setQueryData(serverKeys.server(server.id), result.server);
      setRotating(false);
      setKey(result.license_key);
    },
  });
  const remove = useMutation({
    mutationFn: () => deleteServer(server.id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: serverKeys.servers });
      queryClient.invalidateQueries({ queryKey: quotaKeys.quotas });
      toast.success(`${server.name} was deleted.`);
      navigate('/servers');
    },
  });

  return (
    <>
      <Link to="/servers" className="mb-6 inline-flex items-center gap-1.5 pt-6 text-body text-fg-3 hover:text-fg lg:pt-0">
        <ArrowLeft className="size-4" /> Servers
      </Link>
      <div className="mb-8 flex flex-wrap items-center gap-3">
        <h1 className="min-w-0 text-2xl font-semibold tracking-tight break-words">{server.name}</h1>
        <Badge tone={server.online ? 'ok' : 'neutral'}>
          <LiveDot live={server.online} /> {server.online ? 'Online' : 'Offline'}
        </Badge>
        {reach(server) === 'unreachable' && <Badge tone="warn">Not reachable</Badge>}
        {!server.listed && <Badge>Unlisted</Badge>}
        <Link to={`/servers/${server.id}/panel`} className={classNames(buttonClass({ variant: 'primary' }), 'sm:ml-auto')}>
          <SlidersHorizontal /> Open the panel
        </Link>
      </div>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1fr)_22rem]">
        <div className="flex min-w-0 flex-col gap-6">
          <StatusCard server={server} />

          <Card>
            <CardHeader title="Server page" description="What players see in the server list and on its page." />
            <CardBody>
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  save.mutate();
                }}
              >
                <div className="flex flex-col gap-4">
                  <ServerForm value={fields} onChange={setFields} />
                  <PageForm value={page} onChange={setPage} />
                </div>
                <div className="mt-5 flex items-center justify-end gap-3">
                  {invalid && <span className="text-caption text-bad">{invalid}</span>}
                  <Button type="submit" variant="primary" loading={save.isPending} disabled={!dirty || !fields.name.trim() || !!invalid}>
                    Save changes
                  </Button>
                </div>
              </form>
            </CardBody>
          </Card>
        </div>

        <ServerSide server={server} onRotate={() => setRotating(true)} onDelete={() => setDeleting(true)} />
      </div>

      <Confirm
        open={rotating}
        onOpenChange={setRotating}
        title="Rotate the license key?"
        description="The current key stops working now. A server running on it drops off the list until you restart it with the new key."
        confirmLabel="Rotate key"
        loading={rotate.isPending}
        onConfirm={() => rotate.mutate()}
      />
      <Confirm
        open={deleting}
        onOpenChange={(isOpen) => {
          setDeleting(isOpen);
          setConfirmName('');
        }}
        title={`Delete ${server.name}?`}
        description="Its license key stops working and it leaves the server list. This cannot be undone."
        confirmLabel="Delete server"
        loading={remove.isPending}
        confirmDisabled={confirmName !== server.name}
        onConfirm={() => remove.mutate()}
      >
        <Field label={`Type ${server.name} to confirm`}>{(props) => <Input {...props} value={confirmName} onChange={(e) => setConfirmName(e.target.value)} autoComplete="off" />}</Field>
      </Confirm>
      <LicenseDialog licenseKey={key} onClose={() => setKey(null)} />
    </>
  );
}
