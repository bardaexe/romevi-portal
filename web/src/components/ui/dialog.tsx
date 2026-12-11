import { AlertDialog } from '@base-ui/react/alert-dialog';
import { Dialog as BaseDialog } from '@base-ui/react/dialog';
import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import { cn } from '@/lib/cn';
import { Button } from './button';

const backdrop = 'backdrop-motion fixed inset-0 z-40 bg-black/60 backdrop-blur-[2px]';
const popup =
  'modal-motion fixed top-1/2 left-1/2 z-50 flex max-h-[calc(100dvh-2rem)] w-[min(30rem,calc(100vw-2rem))] flex-col overflow-y-auto rounded-2xl border border-line-strong bg-raised shadow-2xl shadow-black/50 focus:outline-none';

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
  return (
    <BaseDialog.Root open={open} onOpenChange={onOpenChange}>
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className={backdrop} />
        <BaseDialog.Popup className={cn(popup, className)}>
          <div className="flex items-start justify-between gap-4 px-6 pt-5">
            <div>
              <BaseDialog.Title className="text-base font-semibold">{title}</BaseDialog.Title>
              {description && <BaseDialog.Description className="mt-1 text-sm text-muted">{description}</BaseDialog.Description>}
            </div>
            <BaseDialog.Close className="pressable -mr-2 grid size-8 place-items-center rounded-md text-muted hover:bg-white/6 hover:text-fg" aria-label="Close">
              <X className="size-4" />
            </BaseDialog.Close>
          </div>
          {children && <div className="px-6 pt-4 pb-1">{children}</div>}
          {footer && <div className="mt-4 flex justify-end gap-2 border-t border-line px-6 py-4">{footer}</div>}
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
  return (
    <AlertDialog.Root open={open} onOpenChange={onOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Backdrop className={backdrop} />
        <AlertDialog.Popup className={cn(popup, 'w-[min(26rem,calc(100vw-2rem))]')}>
          <div className="px-6 pt-5">
            <AlertDialog.Title className="text-base font-semibold">{title}</AlertDialog.Title>
            <AlertDialog.Description className="mt-1.5 text-sm leading-relaxed text-muted">{description}</AlertDialog.Description>
            {children && <div className="mt-4">{children}</div>}
          </div>
          <div className="mt-5 flex justify-end gap-2 border-t border-line px-6 py-4">
            <AlertDialog.Close render={<Button variant="ghost">Cancel</Button>} />
            <Button variant={destructive ? 'danger' : 'primary'} loading={loading} disabled={confirmDisabled} onClick={onConfirm}>
              {confirmLabel}
            </Button>
          </div>
        </AlertDialog.Popup>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
