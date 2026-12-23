// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation } from '@tanstack/react-query';
import { useEffect, useId, useState } from 'react';
import { toast } from 'sonner';
import { Button } from '../ui/button';
import { Dialog } from '../ui/dialog';
import { Field, Textarea } from '../ui/input';
import { classNames } from '../lib/class-names';
import type { ReportKind } from '../api';
import { useSocial } from '../host';
import { useText } from '../text';
import { REASONS } from './reasons';

/** The most characters in a report's details. */
const DETAILS_MAX = 1000;

interface Props {
  /** Who or what is reported; null closes the dialog. */
  target: { kind: ReportKind; id: string; name: string } | null;
  onClose: () => void;
}

/** Reports a player or a server to staff: a reason and, if they like, what happened. */
export function ReportDialog({ target, onClose }: Props) {
  const text = useText();
  const { api } = useSocial();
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
    mutationFn: () => api.report(target!.kind, target!.id, reason, details),
    onSuccess: () => {
      toast.success(text('reports.sent'));
      onClose();
    },
  });

  const kind = target?.kind ?? 'player';
  return (
    <Dialog
      open={!!target}
      onOpenChange={(open) => !open && onClose()}
      title={target ? text('reports.title', { name: target.name }) : text('reports.titleNone')}
      description={text('reports.text')}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>{text('actions.cancel')}</Button>
          <Button variant="primary" form="report" type="submit" loading={send.isPending} disabled={!reason}>
            {text('reports.send')}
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
          <legend className="mb-1.5 text-secondary font-medium text-fg-2">{text('reports.what')}</legend>
          {REASONS[kind].map(([code, key]) => (
            <label
              key={code}
              className={classNames(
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
              {text(key)}
            </label>
          ))}
        </fieldset>
        <Field label={text('reports.details')} hint={text('reports.detailsHint')} aside={<span className="tabular-nums text-caption text-fg-4">{details.length}/{DETAILS_MAX}</span>}>
          {(props) => <Textarea {...props} value={details} maxLength={DETAILS_MAX} onChange={(e) => setDetails(e.target.value)} />}
        </Field>
      </form>
    </Dialog>
  );
}
