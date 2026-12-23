// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { KeyRound, TriangleAlert } from 'lucide-react';
import { Button } from '@/ui/button';
import { CodeLine } from '@/ui/copy';
import { Dialog } from '@/ui/dialog';

/** The lines of the server's secrets.toml that hold its key. */
export function secretsToml(key: string) {
  return `[server]\nlicense_key = "${key}"`;
}

/** The key, shown the only time the portal has it. */
export function LicenseDialog({ licenseKey, onClose }: { licenseKey: string | null; onClose: () => void }) {
  return (
    <Dialog
      open={!!licenseKey}
      onOpenChange={(open) => !open && onClose()}
      title={
        <span className="flex items-center gap-2">
          <KeyRound className="size-4 text-accent-fg" /> Your license key
        </span>
      }
      description="Your server runs with this key. One server at a time can use it."
      footer={<Button variant="primary" onClick={onClose}>I saved it</Button>}
    >
      {licenseKey && (
        <div className="flex flex-col gap-4">
          <div className="flex gap-2.5 rounded-lg border border-warn/20 bg-warn/8 px-3 py-2.5 text-secondary leading-relaxed text-warn">
            <TriangleAlert className="mt-0.5 size-4 shrink-0" />
            This is the only time you will see it. If you lose it, rotate the key to get a new one.
          </div>
          <CodeLine value={licenseKey} />
          <div>
            <p className="mb-2 text-secondary text-fg-3">
              In your server's <code className="font-mono text-fg">secrets.toml</code>:
            </p>
            <pre className="overflow-x-auto rounded-lg border border-line bg-page p-3 font-mono text-[12.5px] leading-relaxed text-fg/90">{secretsToml(licenseKey)}</pre>
          </div>
        </div>
      )}
    </Dialog>
  );
}
