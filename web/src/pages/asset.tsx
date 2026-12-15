// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, FileCode2, FileText, RotateCcw, Trash2, Undo2, Upload } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Link, useNavigate, useParams } from 'react-router';
import { toast } from 'sonner';
import { Badge, LiveDot } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardBody, CardHeader } from '@/components/ui/card';
import { Confirm } from '@/components/ui/dialog';
import { Field, Input, Textarea } from '@/components/ui/input';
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
  const [label, setLabel] = useState('');
  const [notes, setNotes] = useState('');
  const labelError = label && !/^[A-Za-z0-9.+_-]{1,32}$/.test(label.trim()) ? 'Up to 32 letters, digits, dots, dashes, plus signs or underscores.' : null;

  const send = useMutation({
    mutationFn: (file: File) =>
      upload<{ version: number }>(`/assets/${assetId}/versions`, file, setProgress, { version: label.trim(), notes: notes.trim() }),
    onSuccess: (r) => {
      toast.success(`${label.trim() || `Version ${r.version}`} is live. Your servers get it on their next start.`);
      setLabel('');
      setNotes('');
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
    if (labelError) return toast.error('Fix the version name first.');
    send.mutate(file);
  };

  const busy = send.isPending;
  return (
    <Card>
      <CardHeader title="Upload a new version" description="Name it and say what changed, then drop the zip. It goes live on your servers at their next start." />
      <CardBody className="flex flex-col gap-4">
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-[12rem_1fr]">
          <Field label="Version" hint="Optional, like 1.2.0." error={labelError}>
            {(p) => <Input {...p} value={label} maxLength={32} placeholder="1.2.0" disabled={busy} onChange={(e) => setLabel(e.target.value)} />}
          </Field>
          <Field label="What changed" hint="Optional. Shown with the version.">
            {(p) => <Textarea {...p} value={notes} maxLength={5000} className="min-h-9" rows={2} disabled={busy} onChange={(e) => setNotes(e.target.value)} />}
          </Field>
        </div>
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
          <p className="text-body font-medium">{progress !== null && progress < 1 ? 'Uploading' : 'Checking the package'}</p>
          <div className="mt-3 h-1.5 w-56 overflow-hidden rounded-full bg-fill-2">
            <div className="h-full origin-left rounded-full bg-accent transition-transform duration-200 ease-out" style={{ transform: `scaleX(${progress ?? 0})` }} />
          </div>
        </>
      ) : (
        <>
          <p className="text-body font-medium">
            <span className="pointer-coarse:hidden">Drop the resource zip here</span>
            {/* Nothing to drag on a touch screen. */}
            <span className="hidden pointer-coarse:inline">Choose the resource zip</span>
          </p>
          <p className="mt-1 text-secondary text-fg-3">
            With its manifest.lua{maxBytes !== null && <>, up to {bytes(maxBytes)}</>}. Each upload is a new version.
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
      </CardBody>
    </Card>
  );
}

function VersionRow({ assetId, v, live }: { assetId: string; v: AssetVersion; live: boolean }) {
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(live);
  const lua = (path: string) => path.toLowerCase().endsWith('.lua');
  const scripts = v.files.filter((f) => lua(f.path)).length;
  const name = v.label ?? `v${v.version}`;
  const withdrawn = v.withdrawn_at !== null;
  const toggle = useMutation({
    mutationFn: () => api.patch(`/assets/${assetId}/versions/${v.id}`, { withdrawn: !withdrawn }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.asset(assetId) });
      queryClient.invalidateQueries({ queryKey: keys.assets });
      toast.success(withdrawn ? `${name} is back. Servers get the newest version on their next start.` : `${name} is withdrawn. Servers go back to the previous version on their next start.`);
    },
  });
  return (
    <li className="border-b border-line last:border-0">
      <div className="flex items-center gap-2 pr-3 transition-colors duration-150 hover:bg-fill-1">
        <button className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-0.5 py-3 pl-5 text-left sm:flex-nowrap" onClick={() => setOpen(!open)} aria-expanded={open}>
          <span className={cn('font-mono text-body font-medium', withdrawn && 'text-fg-4 line-through')}>{name}</span>
          {v.label && <span className="font-mono text-caption text-fg-4">#{v.version}</span>}
          {live && <Badge tone="ok">Live</Badge>}
          {withdrawn && <Badge tone="warn">Withdrawn</Badge>}
          <span className="tabular-nums min-w-0 basis-full text-secondary text-fg-3 sm:flex-1 sm:basis-auto sm:truncate">
            {v.files.length} files · {scripts} Lua · {bytes(v.size)} · {ago(v.created_at)}
          </span>
        </button>
        <Button size="sm" variant="ghost" loading={toggle.isPending} onClick={() => toggle.mutate()} title={withdrawn ? 'Send this version to servers again' : 'Stop sending this version to servers'}>
          {withdrawn ? <RotateCcw className="size-3.5" /> : <Undo2 className="size-3.5" />} {withdrawn ? 'Restore' : 'Withdraw'}
        </Button>
      </div>
      {open && v.notes && <p className="whitespace-pre-line px-5 pb-2 text-secondary text-fg/80">{v.notes}</p>}
      {open && (
        <ul className="max-h-72 overflow-y-auto px-5 pb-3">
          {v.files.map((f) => (
            <li key={f.path} className="flex items-center gap-2 py-1 text-secondary">
              {lua(f.path) ? <FileCode2 className="size-3.5 text-accent-fg" /> : <FileText className="size-3.5 text-fg-4" />}
              <span className="min-w-0 flex-1 truncate font-mono text-fg/85">{f.path}</span>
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
                  {asset.versions.map((v) => (
                    <VersionRow key={v.id} assetId={asset.id} v={v} live={v.version === asset.latest_version} />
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
                  servers.data.map((s) => (
                    <label key={s.id} className="flex cursor-pointer items-center gap-3 rounded-lg px-2 py-2 hover:bg-fill-1 pointer-coarse:min-h-11">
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
