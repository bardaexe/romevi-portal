// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { FileCode2, FileText, RotateCcw, Undo2 } from 'lucide-react';
import { useState } from 'react';
import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { classNames } from '@/lib/class-names';
import { ago, bytes } from '@/lib/format';
import { assetKeys, setWithdrawn, type AssetVersion } from '../api';

/** One version of the asset: its label, files and size, and withdrawing or restoring it. */
export function VersionRow({ assetId, version, live }: { assetId: string; version: AssetVersion; live: boolean }) {
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(live);
  const lua = (path: string) => path.toLowerCase().endsWith('.lua');
  const scripts = version.files.filter((file) => lua(file.path)).length;
  const name = version.label ?? `v${version.version}`;
  const has = (path: string) => version.files.some((file) => file.path === path);
  // Servers up to build 14 read only manifest.lua.
  const onlyNewServers = has('manifest.toml') && !has('manifest.lua');
  const withdrawn = version.withdrawn_at !== null;
  const toggle = useMutation({
    mutationFn: () => setWithdrawn(assetId, version.id, !withdrawn),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: assetKeys.asset(assetId) });
      queryClient.invalidateQueries({ queryKey: assetKeys.assets });
      toast.success(withdrawn ? `${name} is back. Servers get the newest version on their next start.` : `${name} is withdrawn. Servers go back to the previous version on their next start.`);
    },
  });
  return (
    <li className="border-b border-line last:border-0">
      <div className="flex items-center gap-2 pr-3 transition-colors duration-150 hover:bg-fill-1">
        <button className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-0.5 py-3 pl-5 text-left sm:flex-nowrap" onClick={() => setOpen(!open)} aria-expanded={open}>
          <span className={classNames('font-mono text-body font-medium', withdrawn && 'text-fg-4 line-through')}>{name}</span>
          {version.label && <span className="font-mono text-caption text-fg-4">#{version.version}</span>}
          {live && <Badge tone="ok">Live</Badge>}
          {withdrawn && <Badge tone="warn">Withdrawn</Badge>}
          <span className="tabular-nums min-w-0 basis-full text-secondary text-fg-3 sm:flex-1 sm:basis-auto sm:truncate">
            {version.files.length} files · {scripts} scripts · {bytes(version.size)} · {ago(version.created_at)}
          </span>
        </button>
        <Button size="sm" variant="ghost" loading={toggle.isPending} onClick={() => toggle.mutate()} title={withdrawn ? 'Send this version to servers again' : 'Stop sending this version to servers'}>
          {withdrawn ? <RotateCcw className="size-3.5" /> : <Undo2 className="size-3.5" />} {withdrawn ? 'Restore' : 'Withdraw'}
        </Button>
      </div>
      {open && version.notes && <p className="whitespace-pre-line px-5 pb-2 text-secondary text-fg/80">{version.notes}</p>}
      {open && onlyNewServers && (
        <p className="px-5 pb-2 text-secondary text-fg-3">Servers of build 14 and older can’t read manifest.toml and won’t start this version. For them, add a manifest.lua beside it.</p>
      )}
      {open && (
        <ul className="max-h-72 overflow-y-auto px-5 pb-3">
          {version.files.map((file) => (
            <li key={file.path} className="flex items-center gap-2 py-1 text-secondary">
              {lua(file.path) ? <FileCode2 className="size-3.5 text-accent-fg" /> : <FileText className="size-3.5 text-fg-4" />}
              <span className="min-w-0 flex-1 truncate font-mono text-fg/85">{file.path}</span>
              <span className="tabular-nums text-fg-4">{bytes(file.size)}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}
