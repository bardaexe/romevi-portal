// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { useEffect, useId, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { Dialog } from '@/components/ui/dialog';
import { Field, Textarea } from '@/components/ui/input';
import { api } from '@/lib/api';
import { cn } from '@/lib/cn';

export type ReportKind = 'player' | 'server';

/** The API's reason codes and how they read. */
export const REASONS: Record<ReportKind, [string, string][]> = {
  player: [
    ['cheating', 'Cheating'],
    ['harassment', 'Harassment or bullying'],
    ['hate', 'Hate speech'],
    ['scam', 'Scam or fraud'],
    ['name_or_picture', 'Offensive name or picture'],
    ['other', 'Something else'],
  ],
  server: [
    ['inappropriate', 'Inappropriate content'],
    ['scam', 'Scam or fraud'],
    ['cheats', 'Sells or allows cheats'],
    ['impersonation', 'Pretends to be someone else'],
    ['other', 'Something else'],
  ],
};

export function reasonLabel(kind: ReportKind, reason: string) {
  return REASONS[kind].find(([code]) => code === reason)?.[1] ?? reason;
}

interface Props {
  /** Who or what is reported; null closes the dialog. */
  target: { kind: ReportKind; id: string; name: string } | null;
  onClose: () => void;
}

/** Reports a player or a server to staff: a reason and, if they like, what happened. */
export function ReportDialog({ target, onClose }: Props) {
  const [reason, setReason] = useState('');
  const [details, setDetails] = useState('');
  const group = useId();
  useEffect(() => {
    if (target) {
      setReason('');
      setDetails('');
    }
  }, [target]);

  const send = useMutation({
    mutationFn: () => api.post('/reports', { kind: target!.kind, target: target!.id, reason, details }),
    onSuccess: () => {
      toast.success('Report sent. Staff will look into it.');
      onClose();
    },
  });

  const kind = target?.kind ?? 'player';
  return (
    <Dialog
      open={!!target}
      onOpenChange={(open) => !open && onClose()}
      title={target ? `Report ${target.name}` : 'Report'}
      description="Staff read every report. They are not told who sent it."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>Cancel</Button>
          <Button variant="primary" form="report" type="submit" loading={send.isPending} disabled={!reason}>
            Send report
          </Button>
        </>
      }
    >
      <form
        id="report"
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (reason) send.mutate();
        }}
      >
        <fieldset className="flex flex-col gap-1">
          <legend className="mb-1.5 text-secondary font-medium text-fg-2">What's wrong?</legend>
          {REASONS[kind].map(([code, label]) => (
            <label
              key={code}
              className={cn(
                'flex h-9 cursor-pointer items-center gap-3 rounded-md px-2.5 text-body transition-colors duration-150',
                reason === code ? 'bg-fill-3 text-fg' : 'text-fg-2 hover:bg-fill-1 hover:text-fg',
              )}
            >
              <input
                type="radio"
                name={group}
                value={code}
                checked={reason === code}
                onChange={() => setReason(code)}
                className="size-3.5 accent-[var(--color-accent)]"
              />
              {label}
            </label>
          ))}
        </fieldset>
        <Field label="What happened" hint="Optional. When, where, and anything that helps staff check." aside={<span className="tabular-nums text-caption text-fg-4">{details.length}/1000</span>}>
          {(p) => <Textarea {...p} value={details} maxLength={1000} onChange={(e) => setDetails(e.target.value)} />}
        </Field>
      </form>
    </Dialog>
  );
}
