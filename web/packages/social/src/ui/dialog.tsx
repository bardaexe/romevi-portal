// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { AlertDialog } from '@base-ui/react/alert-dialog';
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { classNames } from '../lib/class-names';
import { useText } from '../text';
import { Button } from './button';

const backdrop = 'backdrop-motion fixed inset-0 z-40 bg-black/45 backdrop-blur-[2px]';
const popup =
  'glass modal-motion fixed top-1/2 left-1/2 z-50 flex max-h-[86dvh] w-[min(520px,calc(100vw-32px))] flex-col overflow-y-auto rounded-xl bg-glass-solid focus:outline-none';

interface DialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  description?: ReactNode;
  children?: ReactNode;
  footer?: ReactNode;
  className?: string;
}

export function Dialog({ open, onOpenChange, title, description, children, footer, className }: DialogProps) {
  const text = useText();
  return (
    <BaseDialog.Root open={open} onOpenChange={onOpenChange}>
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={backdrop} />
        <BaseDialog.Popup className={classNames(popup, className)}>
          <div className="flex items-start justify-between gap-4 px-6 pt-6">
            <div className="min-w-0">
              <BaseDialog.Title className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{title}</BaseDialog.Title>
              {description && <BaseDialog.Description className="mt-1.5 text-body text-fg-2">{description}</BaseDialog.Description>}
            </div>
            <BaseDialog.Close className="pressable -me-2 grid size-8 shrink-0 place-items-center rounded-md text-fg-3 hover:bg-fill-2 hover:text-fg pointer-coarse:size-10" aria-label={text('actions.close')}>
              <X className="size-4" />
            </BaseDialog.Close>
          </div>
          {children && <div className="px-6 pt-5 pb-1">{children}</div>}
          {footer && <div className="flex flex-wrap items-center justify-end gap-2 px-6 pt-5 pb-6">{footer}</div>}
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}

interface ConfirmProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: ReactNode;
  description: ReactNode;
  confirmLabel: string;
  onConfirm: () => void;
  loading?: boolean;
  destructive?: boolean;
  children?: ReactNode;
  confirmDisabled?: boolean;
}

/** Asks before something that cannot be undone. Focus starts on Cancel. */
export function Confirm({ open, onOpenChange, title, description, confirmLabel, onConfirm, loading, destructive = true, children, confirmDisabled }: ConfirmProps) {
  const text = useText();
  return (
    <AlertDialog.Root open={open} onOpenChange={onOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className={backdrop} />
        <AlertDialog.Popup className={classNames(popup, 'w-[min(440px,calc(100vw-32px))]')}>
          <div className="px-6 pt-6">
            <AlertDialog.Title className="font-display text-section font-semibold tracking-[-0.01em] text-fg">{title}</AlertDialog.Title>
            <AlertDialog.Description className="mt-1.5 text-body text-fg-2">{description}</AlertDialog.Description>
            {children && <div className="mt-4">{children}</div>}
          </div>
          <div className="flex flex-row-reverse items-center gap-2 px-6 pt-5 pb-6">
            <Button variant={destructive ? 'danger-solid' : 'primary'} loading={loading} disabled={confirmDisabled} onClick={onConfirm}>
              {confirmLabel}
            </Button>
            <AlertDialog.Close render={<Button variant="ghost">{text('actions.cancel')}</Button>} />
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
