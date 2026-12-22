// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState, type ReactNode } from 'react';
import { Confirm } from '@/ui/dialog';
import { Field, Textarea } from '@/ui/input';

/** The most characters in a note (the service checks it too). */
const NOTE_MAX = 2000;

/** Asks for the reason before a decision: it goes into the record with the name of who decided. */
export function NoteDialog({ open, onOpenChange, title, description, confirmLabel, destructive, loading, onConfirm, children }: { open: boolean; onOpenChange: (open: boolean) => void; title: string; description: ReactNode; confirmLabel: string; destructive?: boolean; loading: boolean; onConfirm: (note: string) => void; children?: ReactNode }) {
  const [note, setNote] = useState('');
  return (
    <Confirm open={open} onOpenChange={onOpenChange} title={title} description={description} confirmLabel={confirmLabel} destructive={destructive ?? false} loading={loading} confirmDisabled={!note.trim()} onConfirm={() => onConfirm(note.trim())}>
      {children}
      <Field label="Why" hint="Kept in the record with your name.">
        {(props) => <Textarea {...props} value={note} onChange={(e) => setNote(e.target.value)} maxLength={NOTE_MAX} />}
      </Field>
    </Confirm>
  );
}
