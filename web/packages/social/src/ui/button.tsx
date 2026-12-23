// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { cva, type VariantProps } from 'class-variance-authority';
import type { ButtonHTMLAttributes } from 'react';
import { classNames } from '../lib/class-names';
import { Spinner } from './spinner';

/**
 * The launcher's buttons (vilauncher/src/components/ui/button.tsx): one accent primary per screen.
 * On touch screens they grow to 40-44 px so a finger finds them; a mouse sees the launcher's sizes.
 */
export const buttonClass = cva(
  'pressable inline-flex shrink-0 cursor-pointer select-none items-center justify-center gap-2 whitespace-nowrap rounded-md font-medium disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0',
  {
    variants: {
      variant: {
        primary:
          'bg-accent text-white shadow-[inset_0_1px_0_rgb(255_255_255/0.22),0_8px_24px_-8px_color-mix(in_srgb,var(--color-accent)_60%,transparent)] hover:bg-accent-hover',
        secondary: 'glass-thin text-fg hover:bg-fill-3',
        ghost: 'text-fg-2 hover:bg-fill-2 hover:text-fg',
        danger: 'bg-bad/14 text-bad hover:bg-bad/22',
        'danger-solid': 'bg-bad text-white hover:bg-bad/90',
      },
      size: {
        sm: 'h-8 px-3 text-secondary pointer-coarse:h-10 [&_svg]:size-3.5',
        md: 'h-9 px-4 text-body pointer-coarse:h-11 [&_svg]:size-4',
        lg: 'h-12 min-w-44 rounded-lg px-7 text-lead font-semibold tracking-[-0.01em] [&_svg]:size-[18px]',
        'icon-sm': 'size-8 pointer-coarse:size-10 [&_svg]:size-4',
        icon: 'size-9 pointer-coarse:size-11 [&_svg]:size-4',
      },
    },
    defaultVariants: { variant: 'secondary', size: 'md' },
  },
);

type Props = ButtonHTMLAttributes<HTMLButtonElement> & VariantProps<typeof buttonClass> & { loading?: boolean };

export function Button({ className, variant, size, loading, disabled, children, type = 'button', ...props }: Props) {
  return (
    <button
      type={type}
      className={classNames(buttonClass({ variant, size }), className)}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      {...props}
    >
      {loading && <Spinner className="size-3.5" />}
      {children}
    </button>
  );
}
