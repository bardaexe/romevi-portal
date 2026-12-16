// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, Link2, Play } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { COPIED_MS } from '@/ui/copy';
import { classNames } from '@/lib/class-names';
import type { ServerPage } from '../api';

/** How long the page waits for the launcher to take over before it offers the download. */
const LAUNCHER_WAIT_MS = 1500;

/**
 * Opens the server in the ROME VI launcher (`romevi://connect/<server id>`). If nothing takes the
 * link (no launcher installed), the page is still in front a moment later: say where to get it.
 */
export function ConnectButton({ server }: { server: ServerPage }) {
  return (
    <Button
      variant="primary"
      size="lg"
      className="w-full"
      disabled={!server.online}
      onClick={() => {
        let left = false;
        const away = () => {
          left = true;
        };
        window.addEventListener('blur', away, { once: true });
        window.location.href = `romevi://connect/${encodeURIComponent(server.id)}`;
        window.setTimeout(() => {
          window.removeEventListener('blur', away);
          if (!left && document.visibilityState === 'visible') {
            toast('Did the launcher not open?', {
              description: 'Connecting needs the ROME VI launcher on this computer.',
              action: { label: 'Get it', onClick: () => window.location.assign('/downloads') },
            });
          }
        }, LAUNCHER_WAIT_MS);
      }}
    >
      <Play className="size-[18px] fill-current" /> {server.online ? 'Connect' : 'Offline'}
    </Button>
  );
}

export function CopyLink({ id }: { id: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <Button
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(`${window.location.origin}/browse/${id}`);
          setCopied(true);
        } catch {
          toast.error('Copying failed. Copy the address from the address bar.');
        }
      }}
    >
      {/* Cross-fade with a slight blur, like the portal's other copy buttons. */}
      <span className="relative size-4">
        <Link2 className={classNames('absolute inset-0 size-4 transition-[opacity,filter,scale] duration-200 ease-out', copied && 'scale-75 opacity-0 blur-[2px]')} />
        <Check className={classNames('absolute inset-0 size-4 text-ok transition-[opacity,filter,scale] duration-200 ease-out', !copied && 'scale-75 opacity-0 blur-[2px]')} />
      </span>
      {copied ? 'Copied' : 'Copy URL'}
    </Button>
  );
}
