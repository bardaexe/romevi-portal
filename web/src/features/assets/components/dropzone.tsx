// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Upload } from 'lucide-react';
import { useRef, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { Field, Input, Textarea } from '@/ui/input';
import { classNames } from '@/lib/class-names';
import { bytes } from '@/lib/format';
import { quotaKeys } from '@/features/quotas';
import { assetKeys, uploadVersion } from '../api';

/** Uploads a new version of the asset: drop or pick an archive, with an optional label and notes. */
export function Dropzone({ assetId, maxBytes }: { assetId: string; maxBytes: number | undefined }) {
  const queryClient = useQueryClient();
  const input = useRef<HTMLInputElement>(null);
  const [over, setOver] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [label, setLabel] = useState('');
  const [notes, setNotes] = useState('');
  const labelError = label && !/^[A-Za-z0-9.+_-]{1,32}$/.test(label.trim()) ? 'Up to 32 letters, digits, dots, dashes, plus signs or underscores.' : null;

  const send = useMutation({
    mutationFn: (file: File) => uploadVersion(assetId, file, setProgress, { version: label.trim(), notes: notes.trim() }),
    onSuccess: (result) => {
      toast.success(`${label.trim() || `Version ${result.version}`} is live. Your servers get it on their next start.`);
      setLabel('');
      setNotes('');
      queryClient.invalidateQueries({ queryKey: assetKeys.asset(assetId) });
      queryClient.invalidateQueries({ queryKey: assetKeys.assets });
      queryClient.invalidateQueries({ queryKey: quotaKeys.quotas });
    },
    onSettled: () => setProgress(null),
  });

  const pick = (file: File | undefined) => {
    if (!file) return;
    if (!file.name.toLowerCase().endsWith('.zip')) return toast.error('Upload the resource as a .zip file.');
    if (maxBytes !== undefined && file.size > maxBytes) return toast.error(`Uploads can be up to ${bytes(maxBytes)}.`);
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
            {(props) => <Input {...props} value={label} maxLength={32} placeholder="1.2.0" disabled={busy} onChange={(e) => setLabel(e.target.value)} />}
          </Field>
          <Field label="What changed" hint="Optional. Shown with the version.">
            {(props) => <Textarea {...props} value={notes} maxLength={5000} className="min-h-9" rows={2} disabled={busy} onChange={(e) => setNotes(e.target.value)} />}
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
      className={classNames(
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
            With its manifest.pluto (or manifest.lua){maxBytes !== undefined && <>, up to {bytes(maxBytes)}</>}. Each upload is a new version.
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
