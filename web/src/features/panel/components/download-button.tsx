// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Download } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { Button } from '@/ui/button';
import { toastError } from '@/lib/feedback';
import { usePanel } from '../context';
import { isGivenUp } from '../confirmation';
import { download } from '../download';

/** Downloads a file of the server through the portal; pressed again, it stops. With a `label` it is a whole button. */
export function DownloadButton({ kind, name, label }: { kind: Parameters<typeof download>[1]; name: string; label?: string }) {
  const { id } = usePanel();
  const [done, setDone] = useState<number | null>(null);
  const stop = useRef<AbortController | null>(null);
  useEffect(() => () => stop.current?.abort(), []);
  const start = async () => {
    const running = new AbortController();
    stop.current = running;
    setDone(0);
    try {
      await download(id, kind, name, setDone, running.signal);
    } catch (error) {
      if (!running.signal.aborted && !isGivenUp(error)) toastError(error, 'The download did not finish. Try again.');
    }
    setDone(null);
  };
  if (done !== null) {
    return (
      <Button size="sm" variant="ghost" aria-label="Stop the download" className="tabular-nums" onClick={() => stop.current?.abort()}>
        {Math.round(done * 100)} %
      </Button>
    );
  }
  return (
    <Button size={label ? 'sm' : 'icon-sm'} variant={label ? 'secondary' : 'ghost'} aria-label={label ?? 'Download'} title={label ? undefined : 'Download'} onClick={() => void start()}>
      <Download /> {label}
    </Button>
  );
}
