// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { InputHTMLAttributes, ReactNode, TextareaHTMLAttributes } from 'react';
import { useId } from 'react';
import { classNames } from '../lib/class-names';

const control =
  'w-full rounded-md border border-line bg-fill-1 px-3 text-body text-fg placeholder:text-fg-4 transition-colors duration-150 hover:border-line-2 focus-visible:border-accent/60 focus-visible:bg-fill-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/25 aria-invalid:border-bad/60 disabled:opacity-45';

export function Input({ className, ...props }: InputHTMLAttributes<HTMLInputElement>) {
  return <input className={classNames(control, 'h-9 pointer-coarse:h-11', className)} {...props} />;
}

export function Textarea({ className, ...props }: TextareaHTMLAttributes<HTMLTextAreaElement>) {
  return <textarea className={classNames(control, 'min-h-24 resize-y py-2 leading-5', className)} {...props} />;
}

interface FieldProps {
  label: string;
  hint?: ReactNode;
  error?: string | null;
  /** Right of the label (a "Forgot?" link, a counter). */
  aside?: ReactNode;
  children: (props: { id: string; 'aria-invalid'?: true; 'aria-describedby'?: string }) => ReactNode;
}

/** A labelled control with a hint or an error under it, wired for screen readers. */
export function Field({ label, hint, error, aside, children }: FieldProps) {
  const id = useId();
  const noteId = `${id}-note`;
  const note = error || hint;
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-2">
        <label htmlFor={id} className="text-secondary font-medium text-fg-2">
          {label}
        </label>
        {aside}
      </div>
      {children({ id, 'aria-invalid': error ? true : undefined, 'aria-describedby': note ? noteId : undefined })}
      {note && (
        <p id={noteId} className={classNames('text-caption leading-relaxed', error ? 'text-bad' : 'text-fg-3')}>
          {note}
        </p>
      )}
    </div>
  );
}
