// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useId } from 'react';
import { Link } from 'react-router';
import { Checkbox } from '@/ui/switch';

const LABEL = 'I agree to the Terms';

/** "I agree to the Terms", never ticked beforehand; the pages open beside the form. */
export function TermsCheckbox({ checked, onChange, error }: { checked: boolean; onChange: (checked: boolean) => void; error: string | null }) {
  const note = useId();
  const link = 'text-fg-2 underline underline-offset-2 hover:text-fg';
  return (
    <div className="flex flex-col gap-1.5">
      <label className="flex cursor-pointer items-center gap-3 text-body text-fg pointer-coarse:min-h-11">
        <Checkbox label={LABEL} checked={checked} onCheckedChange={onChange} invalid={!!error} describedBy={note} />
        {LABEL}
      </label>
      <p id={note} className={error ? 'text-caption leading-relaxed text-bad' : 'text-caption leading-relaxed text-fg-3'}>
        {error ? `${error} ` : null}
        Read the{' '}
        <Link to="/terms" target="_blank" className={link}>
          Terms
        </Link>{' '}
        and the{' '}
        <Link to="/privacy" target="_blank" className={link}>
          Privacy
        </Link>{' '}
        page.
      </p>
    </div>
  );
}
