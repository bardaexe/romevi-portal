// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { classNames } from '@/lib/class-names';

/** From this share of the limit on, the meter warns. */
const NEARLY_FULL = 0.8;

/** Usage against a plan limit. No limit: an empty track labelled unlimited. */
export function Meter({ used, max, label, format = String }: { used: number; max: number | null; label: string; format?: (value: number) => string }) {
  const fraction = max === null ? 0 : max === 0 ? 1 : Math.min(1, used / max);
  const tone = fraction >= 1 ? 'bg-bad' : fraction >= NEARLY_FULL ? 'bg-warn' : 'bg-accent';
  return (
    <div>
      <div className="mb-2 flex items-baseline justify-between text-body">
        <span className="text-fg-3">{label}</span>
        <span className="text-fg tabular-nums">
          {format(used)}
          <span className="text-fg-4"> / {max === null ? 'Unlimited' : format(max)}</span>
        </span>
      </div>
      <div className="h-2 overflow-hidden rounded-full bg-fill-2" role="meter" aria-label={label} aria-valuenow={used} aria-valuemin={0} aria-valuemax={max ?? undefined}>
        <div className={classNames('h-full origin-left rounded-full transition-transform duration-300 ease-out', tone)} style={{ transform: `scaleX(${fraction})` }} />
      </div>
    </div>
  );
}
