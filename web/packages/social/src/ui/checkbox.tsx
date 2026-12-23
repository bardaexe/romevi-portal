// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Checkbox as BaseCheckbox } from '@base-ui/react/checkbox';
import { Check } from 'lucide-react';

export function Checkbox({
  checked,
  onCheckedChange,
  label,
  invalid,
  describedBy,
}: {
  checked: boolean;
  onCheckedChange: (nextChecked: boolean) => void;
  label: string;
  /** Marks it for screen readers when a form refuses it unchecked. */
  invalid?: boolean;
  /** The id of the text that explains it (a hint or an error). */
  describedBy?: string;
}) {
  return (
    <BaseCheckbox.Root
      checked={checked}
      onCheckedChange={(nextChecked) => onCheckedChange(nextChecked)}
      aria-label={label}
      aria-invalid={invalid || undefined}
      aria-describedby={describedBy}
      className="pressable grid size-[18px] shrink-0 cursor-pointer place-items-center rounded-[5px] border border-line-2 bg-fill-1 aria-invalid:border-bad/60 data-checked:border-accent data-checked:bg-accent"
    >
      <BaseCheckbox.Indicator className="text-white">
        <Check className="size-3" strokeWidth={3} />
      </BaseCheckbox.Indicator>
    </BaseCheckbox.Root>
  );
}
