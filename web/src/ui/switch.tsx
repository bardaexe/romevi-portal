// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Checkbox as BaseCheckbox } from '@base-ui/react/checkbox';
import { Switch as BaseSwitch } from '@base-ui/react/switch';
import { Check } from 'lucide-react';

/** The launcher's switch: grey off, accent on. */
export function Switch({ checked, onCheckedChange, disabled, label }: { checked: boolean; onCheckedChange: (nextChecked: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <BaseSwitch.Root
      checked={checked}
      onCheckedChange={(nextChecked) => onCheckedChange(nextChecked)}
      disabled={disabled}
      aria-label={label}
      className="relative inline-flex h-5 w-9 shrink-0 cursor-pointer items-center rounded-full bg-fill-4 transition-colors duration-200 ease-out data-checked:bg-accent data-disabled:cursor-not-allowed data-disabled:opacity-45"
    >
      <BaseSwitch.Thumb className="pointer-events-none absolute top-1/2 left-0.5 block size-4 -translate-y-1/2 rounded-full bg-white shadow-[0_1px_3px_rgb(0_0_0/0.35)] transition-[left] duration-200 ease-out data-checked:left-[18px]" />
    </BaseSwitch.Root>
  );
}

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
