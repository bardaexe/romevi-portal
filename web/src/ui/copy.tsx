// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Check, Copy } from 'lucide-react';
import { useEffect, useState } from 'react';
import { toast } from 'sonner';
import { classNames } from '@/lib/class-names';

/** How long a copy button shows that it copied. */
export const COPIED_MS = 1600;

export function CopyButton({ value, label = 'Copy', className }: { value: string; label?: string; className?: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_MS);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <button
      type="button"
      aria-label={label}
      className={classNames('pressable grid size-8 shrink-0 place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg pointer-coarse:size-10', className)}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(value);
          setCopied(true);
        } catch {
          toast.error('Copying failed. Select the text and copy it yourself.');
        }
      }}
    >
      {/* Cross-fade with a slight blur: the two icons never look like they overlap. */}
      <span className="relative size-4">
        <Copy className={classNames('absolute inset-0 size-4 transition-[opacity,filter,scale] duration-200 ease-out', copied && 'scale-75 opacity-0 blur-[2px]')} />
        <Check className={classNames('absolute inset-0 size-4 text-ok transition-[opacity,filter,scale] duration-200 ease-out', !copied && 'scale-75 opacity-0 blur-[2px]')} />
      </span>
    </button>
  );
}

/** A secret or a command in a mono box, with a copy button. */
export function CodeLine({ value, masked = false }: { value: string; masked?: boolean }) {
  return (
    <div className="flex items-center gap-2 rounded-md border border-line bg-fill-1 py-0.5 pr-0.5 pl-3">
      <code className={classNames('min-w-0 flex-1 truncate font-mono text-secondary text-fg', masked && 'blur-[3px] hover:blur-none transition-[filter] duration-200')}>{value}</code>
      <CopyButton value={value} />
    </div>
  );
}
