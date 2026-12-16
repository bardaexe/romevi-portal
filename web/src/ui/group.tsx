// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { createContext, useContext, type ReactNode } from 'react';
import { classNames } from '@/lib/class-names';

/** Inside FlatGroups groups lose their card: rows sit on the page between 1 px lines (the launcher's Settings). */
const Flat = createContext(false);

export function FlatGroups({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <Flat.Provider value>
      <div className={classNames('space-y-10', className)}>{children}</div>
    </Flat.Provider>
  );
}

/** A titled group of rows; on a card, or flat under FlatGroups. */
export function Group({ title, description, children, className, action }: { title?: ReactNode; description?: ReactNode; children: ReactNode; className?: string; action?: ReactNode }) {
  const flat = useContext(Flat);
  return (
    <section className={classNames(flat ? 'space-y-1' : 'space-y-2', className)}>
      {(title || action || description) && (
        <div className={classNames('flex items-end justify-between gap-4', flat ? 'pb-2' : 'px-1')}>
          <div>
            {title && <h2 className={classNames('font-semibold text-fg', flat ? 'text-lead' : 'text-body')}>{title}</h2>}
            {description && <p className="mt-0.5 max-w-[680px] text-secondary text-fg-3">{description}</p>}
          </div>
          {action}
        </div>
      )}
      <div className={flat ? 'divide-y divide-line border-y border-line' : 'divide-y divide-line overflow-hidden rounded-lg border border-line bg-fill-1'}>{children}</div>
    </section>
  );
}

/**
 * One row: what it is on the left, its control on the right (or under it when stacked). When the
 * row is too narrow for both (a phone), the control wraps under the label instead of squeezing it.
 */
export function Row({ label, hint, children, className, stacked }: { label: ReactNode; hint?: ReactNode; children?: ReactNode; className?: string; stacked?: boolean }) {
  const flat = useContext(Flat);
  return (
    <div className={classNames('flex', flat ? 'min-h-16 py-[18px]' : 'min-h-13 px-4 py-3', stacked ? 'flex-col gap-6' : 'flex-wrap items-center gap-x-6 gap-y-3', className)}>
      <div className={classNames('min-w-0 flex-1', !stacked && 'basis-[13rem]')}>
        <div className={classNames('text-fg', flat ? 'text-lead' : 'text-body')}>{label}</div>
        {hint && <div className={classNames('max-w-[680px] text-secondary text-fg-3', flat ? 'mt-1' : 'mt-0.5')}>{hint}</div>}
      </div>
      {children && <div className={classNames('flex max-w-full shrink-0 items-center gap-2', stacked && 'w-full flex-col items-stretch')}>{children}</div>}
    </div>
  );
}
