// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Confirm } from '@/ui/dialog';
import { Field, Textarea } from '@/ui/input';
import { dateTime } from '@/lib/format';
import { KINDS, liftBlock, modKeys, type Block } from '../api';

/** The most characters in a reason (the API checks it). */
const REASON_MAX = 1000;

/** Every entry, those in force first; a lifted one stays with who lifted it and why. */
export function BlockList({ blocks }: { blocks: Block[] }) {
  const queryClient = useQueryClient();
  const [lifting, setLifting] = useState<Block | null>(null);
  const [reason, setReason] = useState('');
  const close = () => {
    setLifting(null);
    setReason('');
  };
  const lift = useMutation({
    mutationFn: (id: string) => liftBlock(id, reason.trim()),
    onSuccess: () => {
      toast.success('No longer blocked.');
      close();
      return queryClient.invalidateQueries({ queryKey: modKeys.blocks });
    },
  });
  return (
    <Card className="divide-y divide-line overflow-hidden">
      {blocks.map((block) => (
        <BlockRow key={block.id} block={block} onLift={() => setLifting(block)} />
      ))}
      {!blocks.length && <p className="px-5 py-4 text-secondary text-fg-3">Nothing is blocked.</p>}
      <Confirm
        open={!!lifting}
        onOpenChange={(open) => !open && close()}
        title={`Unblock ${lifting?.name ?? ''}?`}
        description="Servers may use it again within minutes."
        confirmLabel="Unblock"
        destructive={false}
        loading={lift.isPending}
        confirmDisabled={!reason.trim()}
        onConfirm={() => lifting && lift.mutate(lifting.id)}
      >
        <Field label="Why" hint="Kept in the record with your name.">
          {(props) => <Textarea {...props} value={reason} maxLength={REASON_MAX} onChange={(event) => setReason(event.target.value)} />}
        </Field>
      </Confirm>
    </Card>
  );
}

function BlockRow({ block, onLift }: { block: Block; onLift: () => void }) {
  return (
    <div className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-start">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <Badge tone={block.lifted_at ? 'neutral' : 'accent'}>{block.lifted_at ? 'lifted' : 'blocked'}</Badge>
          <span className="truncate font-medium">{block.name}</span>
          <span className="text-secondary text-fg-3">· {KINDS.find((one) => one.kind === block.kind)?.label}</span>
        </div>
        <p className="mt-1 text-caption break-all text-fg-3">{block.value}</p>
        <p className="mt-1.5 max-w-[65ch] text-body break-words text-fg-2">Players read: {block.why}</p>
        <p className="mt-1 max-w-[65ch] text-body whitespace-pre-line break-words text-fg-2">{block.reason}</p>
        <p className="mt-1.5 text-caption text-fg-4">
          {dateTime(block.created_at)} by {block.created_by ? `@${block.created_by}` : 'a deleted account'}
        </p>
        {block.lifted_at && (
          <p className="mt-0.5 text-caption break-words text-fg-4">
            Lifted {dateTime(block.lifted_at)} by {block.lifted_by ? `@${block.lifted_by}` : 'a deleted account'}: {block.lift_reason}
          </p>
        )}
      </div>
      {!block.lifted_at && (
        <Button size="sm" onClick={onLift}>
          Unblock
        </Button>
      )}
    </div>
  );
}
