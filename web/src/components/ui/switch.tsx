import { Checkbox as BaseCheckbox } from '@base-ui/react/checkbox';
import { Switch as BaseSwitch } from '@base-ui/react/switch';
import { Check } from 'lucide-react';

export function Switch({ checked, onCheckedChange, disabled, label }: { checked: boolean; onCheckedChange: (v: boolean) => void; disabled?: boolean; label: string }) {
  return (
    <BaseSwitch.Root
      checked={checked}
      onCheckedChange={(v) => onCheckedChange(v)}
      disabled={disabled}
      aria-label={label}
      className="relative inline-flex h-5 w-9 shrink-0 rounded-full bg-white/12 p-0.5 transition-[background-color] duration-200 ease-out data-checked:bg-accent data-disabled:opacity-50"
    >
      <BaseSwitch.Thumb className="size-4 rounded-full bg-white shadow-sm transition-transform duration-200 ease-[var(--ease-out)] data-checked:translate-x-4" />
    </BaseSwitch.Root>
  );
}

export function Checkbox({ checked, onCheckedChange, label }: { checked: boolean; onCheckedChange: (v: boolean) => void; label: string }) {
  return (
    <BaseCheckbox.Root
      checked={checked}
      onCheckedChange={(v) => onCheckedChange(v)}
      aria-label={label}
      className="pressable grid size-[18px] shrink-0 place-items-center rounded-[5px] border border-line-strong bg-surface data-checked:border-accent data-checked:bg-accent"
    >
      <BaseCheckbox.Indicator className="text-accent-fg">
        <Check className="size-3" strokeWidth={3} />
      </BaseCheckbox.Indicator>
    </BaseCheckbox.Root>
  );
}
