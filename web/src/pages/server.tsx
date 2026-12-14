import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, ArrowUpRight, KeyRound, Package, RotateCw, Trash2, TriangleAlert } from 'lucide-react';
import { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { toast } from 'sonner';
import { LicenseDialog } from '@/components/license-dialog';
import { ServerForm, useServerFields } from '@/components/server-form';
import { PageForm, PagePictures, pageError, pageFields, pagePatch, samePage } from '@/components/server-page-form';
import { Badge, LiveDot } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardBody, CardHeader } from '@/components/ui/card';
import { CodeLine } from '@/components/ui/copy';
import { Confirm } from '@/components/ui/dialog';
import { Field, Input } from '@/components/ui/input';
import { Skeleton } from '@/components/ui/skeleton';
import { api } from '@/lib/api';
import { ago, dateTime } from '@/lib/format';
import { keys, useAssets, useServer } from '@/lib/queries';
import { overUdp, reach } from '@/lib/reachable';
import type { Server, WithLicense } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

/** Why an online server is not in the list, and how to fix it. Nothing while it is offline or reachable. */
function Reachability({ server }: { server: Server }) {
  const state = reach(server);
  if (state === 'checking') {
    return <p className="mt-5 text-secondary text-fg-3">Checking that players can reach it from the internet…</p>;
  }
  if (state !== 'unreachable') return null;
  const port = server.port ?? 46060;
  const udp = overUdp(server.version);
  return (
    <div role="status" className="mt-5 flex gap-2.5 rounded-lg border border-warn/20 bg-warn/8 px-3 py-2.5 text-secondary leading-relaxed text-warn">
      <TriangleAlert className="mt-0.5 size-4 shrink-0" />
      <div className="flex min-w-0 flex-col gap-2">
        <p className="font-medium">
          Not reachable from the internet, so {server.listed ? 'it is not in the server list' : 'players cannot join it'}: {server.probe_error}.
        </p>
        {server.probe_error === 'identity mismatch' ? (
          <p>
            Something answered on port {port} with another server key than the one your server reported. Make sure no other ROME VI server runs on that
            address and port; if you just restarted the server, wait for the next check.
          </p>
        ) : udp ? (
          <p>
            Open UDP port {port} in the server's firewall, in your router (port forwarding, if you host at home) and in your hosting provider's firewall,
            and listen on <code className="font-mono">0.0.0.0</code>: put <code className="font-mono break-all">endpoint_add_udp "0.0.0.0:{port}"</code> in{' '}
            <code className="font-mono">server.cfg</code>. Some providers filter UDP unless you allow it.
          </p>
        ) : (
          <p>
            Open TCP and UDP port {port} in the server's firewall and in your router (port forwarding, if you host at home), and listen on{' '}
            <code className="font-mono">0.0.0.0</code>: put <code className="font-mono break-all">endpoint_add_tcp "0.0.0.0:{port}"</code> in{' '}
            <code className="font-mono">server.cfg</code>.
          </p>
        )}
        <p>A VPN on the server's PC usually blocks incoming players: turn it off, or forward the port through the VPN.</p>
        <p className="text-fg-3">The portal checks again about once a minute.</p>
      </div>
    </div>
  );
}

function Stat({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div>
      <dt className="text-caption text-fg-3">{label}</dt>
      <dd className="tabular-nums mt-1 truncate text-body">{children}</dd>
    </div>
  );
}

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
  const assets = useAssets();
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
    mutationFn: () => api.patch<Server>(`/servers/${server.id}`, { ...fields, ...pagePatch(page) }),
    onSuccess: (s) => {
      queryClient.setQueryData(keys.server(s.id), s);
      queryClient.invalidateQueries({ queryKey: keys.servers });
      toast.success('Saved.');
    },
  });
  const rotate = useMutation({
    mutationFn: () => api.post<WithLicense>(`/servers/${server.id}/license`),
    onSuccess: (r) => {
      queryClient.setQueryData(keys.server(server.id), r.server);
      setRotating(false);
      setKey(r.license_key);
    },
  });
  const remove = useMutation({
    mutationFn: () => api.delete(`/servers/${server.id}`),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.servers });
      queryClient.invalidateQueries({ queryKey: keys.subscription });
      toast.success(`${server.name} was deleted.`);
      navigate('/servers');
    },
  });

  const assigned = assets.data?.filter((a) => a.server_ids.includes(server.id)) ?? [];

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
      </div>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-[minmax(0,1fr)_22rem]">
        <div className="flex min-w-0 flex-col gap-6">
          <Card>
            <CardHeader title="Status" description={server.online ? `Last heartbeat ${ago(server.heartbeat_at)}` : 'Start your server with its license key to bring it online.'} />
            <CardBody>
              <dl className="grid grid-cols-2 gap-5 sm:grid-cols-4">
                <Stat label="Address">{server.online ? `${server.address}:${server.port}` : '—'}</Stat>
                <Stat label="Players">{server.online ? `${server.players} / ${server.max_players}` : '—'}</Stat>
                <Stat label="Mode">{server.game_mode || '—'}</Stat>
                <Stat label="Version">{server.version || '—'}</Stat>
              </dl>
              {server.key && (
                <div className="mt-5">
                  <p className="text-caption text-fg-3">Server key</p>
                  <p className="mt-1 font-mono text-secondary break-all text-fg-2">{server.key}</p>
                  <p className="mt-1 text-caption text-fg-4">
                    Players' games check that the server shows this key. Keep the server's <code className="font-mono">db</code> folder when you move or
                    reinstall it, or it makes a new one.
                  </p>
                </div>
              )}
              <Reachability server={server} />
            </CardBody>
          </Card>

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
              <Button onClick={() => setRotating(true)}>
                <RotateCw className="size-4" /> Rotate key
              </Button>
            </CardBody>
          </Card>

          <Card>
            <CardHeader title="Assets on this server" action={<Link to="/assets" className="text-secondary text-fg-3 hover:text-fg pointer-coarse:-my-3.5 pointer-coarse:py-3.5 pointer-coarse:inline-block">Manage</Link>} />
            <CardBody>
              {assigned.length ? (
                <ul className="flex flex-col gap-2">
                  {assigned.map((a) => (
                    <li key={a.id}>
                      <Link to={`/assets/${a.id}`} className="flex min-w-0 items-center gap-2 text-body hover:text-accent-fg">
                        <Package className="size-4 shrink-0 text-fg-3" /> <span className="truncate">{a.name}</span>
                        {a.latest_version && <span className="shrink-0 text-caption text-fg-4">v{a.latest_version}</span>}
                      </Link>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="text-secondary text-fg-3">None yet. Assign assets from their page.</p>
              )}
            </CardBody>
          </Card>

          <Card>
            <CardHeader title="Running it" />
            <CardBody className="flex flex-col gap-3 text-secondary text-fg-3">
              <p>
                In <code className="font-mono text-fg">server.cfg</code>, set the key; the server reports itself and keeps the license while it runs.
              </p>
              <CodeLine value={`set license_key "${server.license_prefix.replace('…', '...')}"`} />
              <p>Created {dateTime(server.created_at)}.</p>
            </CardBody>
          </Card>

          <Button variant="danger" onClick={() => setDeleting(true)}>
            <Trash2 className="size-4" /> Delete server
          </Button>
        </div>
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
        onOpenChange={(o) => {
          setDeleting(o);
          setConfirmName('');
        }}
        title={`Delete ${server.name}?`}
        description="Its license key stops working and it leaves the server list. This cannot be undone."
        confirmLabel="Delete server"
        loading={remove.isPending}
        confirmDisabled={confirmName !== server.name}
        onConfirm={() => remove.mutate()}
      >
        <Field label={`Type ${server.name} to confirm`}>{(p) => <Input {...p} value={confirmName} onChange={(e) => setConfirmName(e.target.value)} autoComplete="off" />}</Field>
      </Confirm>
      <LicenseDialog licenseKey={key} onClose={() => setKey(null)} />
    </>
  );
}
