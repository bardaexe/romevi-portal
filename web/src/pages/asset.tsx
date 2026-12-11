import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, FileCode2, FileText, Lock, Trash2, Upload } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { toast } from 'sonner';
import { Badge, LiveDot } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardBody, CardHeader } from '@/components/ui/card';
import { Confirm } from '@/components/ui/dialog';
import { Skeleton } from '@/components/ui/skeleton';
import { Checkbox } from '@/components/ui/switch';
import { api, upload } from '@/lib/api';
import { cn } from '@/lib/cn';
import { ago, bytes } from '@/lib/format';
import { keys, useAsset, useServers, useSubscription } from '@/lib/queries';
import type { AssetDetail, AssetVersion } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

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

function Dropzone({ assetId, maxBytes }: { assetId: string; maxBytes: number | null }) {
  const queryClient = useQueryClient();
  const input = useRef<HTMLInputElement>(null);
  const [over, setOver] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);

  const send = useMutation({
    mutationFn: (file: File) => upload<{ version: number }>(`/assets/${assetId}/versions`, file, setProgress),
    onSuccess: (r) => {
      toast.success(`Version ${r.version} is protected and ready.`);
      queryClient.invalidateQueries({ queryKey: keys.asset(assetId) });
      queryClient.invalidateQueries({ queryKey: keys.assets });
      queryClient.invalidateQueries({ queryKey: keys.subscription });
    },
    onSettled: () => setProgress(null),
  });

  const pick = (file: File | undefined) => {
    if (!file) return;
    if (!file.name.toLowerCase().endsWith('.zip')) return toast.error('Upload the resource as a .zip file.');
    if (maxBytes !== null && file.size > maxBytes) return toast.error(`Your plan allows uploads up to ${bytes(maxBytes)}.`);
    send.mutate(file);
  };

  const busy = send.isPending;
  return (
    <div
      onDragOver={(e) => {
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        if (!busy) pick(e.dataTransfer.files[0]);
      }}
      className={cn(
        'relative flex flex-col items-center rounded-lg border border-dashed px-6 py-10 text-center transition-[border-color,background-color] duration-150',
        over ? 'border-accent bg-accent-soft' : 'border-line-2 bg-page/40',
      )}
    >
      <div className="mb-3 grid size-10 place-items-center rounded-lg bg-fill-2 text-fg-3">
        <Upload className="size-5" />
      </div>
      {busy ? (
        <>
          <p className="text-body font-medium">{progress !== null && progress < 1 ? 'Uploading' : 'Obfuscating and encrypting'}</p>
          <div className="mt-3 h-1.5 w-56 overflow-hidden rounded-full bg-fill-2">
            <div className="h-full origin-left rounded-full bg-accent transition-transform duration-200 ease-out" style={{ transform: `scaleX(${progress ?? 0})` }} />
          </div>
        </>
      ) : (
        <>
          <p className="text-body font-medium">Drop the resource zip here</p>
          <p className="mt-1 text-secondary text-fg-3">
            With its fxmanifest.lua{maxBytes !== null && <>, up to {bytes(maxBytes)}</>}. Each upload is a new version.
          </p>
          <Button className="mt-4" size="sm" onClick={() => input.current?.click()}>
            Choose file
          </Button>
        </>
      )}
      <input
        ref={input}
        type="file"
        accept=".zip,application/zip"
        className="hidden"
        onChange={(e) => {
          pick(e.target.files?.[0]);
          e.target.value = '';
        }}
      />
    </div>
  );
}

function VersionRow({ v, latest }: { v: AssetVersion; latest: boolean }) {
  const [open, setOpen] = useState(latest);
  const lua = v.files.filter((f) => f.obfuscated).length;
  return (
    <li className="border-b border-line last:border-0">
      <button className="flex w-full items-center gap-3 px-5 py-3 text-left transition-colors duration-150 hover:bg-fill-1" onClick={() => setOpen(!open)} aria-expanded={open}>
        <span className="font-mono text-body font-medium">v{v.version}</span>
        {latest && <Badge tone="ok">Live</Badge>}
        <span className="tabular-nums flex-1 truncate text-secondary text-fg-3">
          {v.files.length} files · {lua} obfuscated · {bytes(v.size)} · {ago(v.created_at)}
        </span>
      </button>
      {open && (
        <ul className="max-h-72 overflow-y-auto px-5 pb-3">
          {v.files.map((f) => (
            <li key={f.path} className="flex items-center gap-2 py-1 text-secondary">
              {f.obfuscated ? <FileCode2 className="size-3.5 text-accent-fg" /> : <FileText className="size-3.5 text-fg-4" />}
              <span className="min-w-0 flex-1 truncate font-mono text-fg/85">{f.path}</span>
              {f.obfuscated && <Lock className="size-3 text-accent-fg/70" aria-label="Obfuscated" />}
              <span className="tabular-nums text-fg-4">{bytes(f.size)}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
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
    mutationFn: () => api.put(`/assets/${asset.id}/servers`, { server_ids: selected }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.asset(asset.id) });
      queryClient.invalidateQueries({ queryKey: keys.assets });
      toast.success('Servers updated. They pick it up on their next start.');
    },
  });
  const remove = useMutation({
    mutationFn: () => api.delete(`/assets/${asset.id}`),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.assets });
      queryClient.invalidateQueries({ queryKey: keys.subscription });
      navigate('/assets');
    },
  });

  return (
    <>
      <Link to="/assets" className="mb-6 inline-flex items-center gap-1.5 text-body text-fg-3 hover:text-fg">
        <ArrowLeft className="size-4" /> Assets
      </Link>
      <div className="mb-8">
        <h1 className="font-mono text-2xl font-semibold tracking-tight">{asset.name}</h1>
        {asset.description && <p className="mt-1.5 max-w-[680px] text-body text-fg-3">{asset.description}</p>}
      </div>

      <div className="grid gap-6 lg:grid-cols-[1fr_22rem]">
        <div className="flex flex-col gap-6">
          <Dropzone assetId={asset.id} maxBytes={subscription.data?.plan.max_asset_bytes ?? null} />
          <Card className="overflow-hidden">
            <CardHeader title="Versions" description="Servers always get the newest. The last 10 are kept." />
            {asset.versions.length ? (
              <ul>
                {asset.versions.map((v, i) => (
                  <VersionRow key={v.id} v={v} latest={i === 0} />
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
            <CardHeader title="Servers" description="Only these can fetch and decrypt it." />
            <CardBody className="flex flex-col gap-1">
              {servers.data?.length ? (
                servers.data.map((s) => (
                  <label key={s.id} className="flex cursor-pointer items-center gap-3 rounded-lg px-2 py-2 hover:bg-fill-1">
                    <Checkbox
                      label={s.name}
                      checked={selected.includes(s.id)}
                      onCheckedChange={(on) => setSelected((list) => (on ? [...list, s.id] : list.filter((x) => x !== s.id)))}
                    />
                    <span className="min-w-0 flex-1 truncate text-body">{s.name}</span>
                    <LiveDot live={s.online} />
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
            <CardHeader title="How it is protected" />
            <CardBody className="flex flex-col gap-2 text-secondary leading-relaxed text-fg-3">
              <p>Lua files are obfuscated: local names, strings and layout are gone, behaviour is the same.</p>
              <p>The package is encrypted with its own key. A server gets that key only while it holds its license, sealed to a key the server makes for that one request.</p>
              <p className="text-fg-4">Client scripts still run on players' machines, so obfuscation makes them hard to reuse, not impossible to read.</p>
            </CardBody>
          </Card>
          <Button variant="danger" onClick={() => setDeleting(true)}>
            <Trash2 className="size-4" /> Delete asset
          </Button>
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
