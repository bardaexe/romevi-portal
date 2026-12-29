// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState } from 'react';
import { Card } from '@/ui/card';
import { classNames } from '@/lib/class-names';

export interface Point {
  /** When, as the reader is told. */
  label: string;
  value: number;
}

const HEIGHT = 96;
/** A bar with something in it is never thinner than this, in the chart's own units. */
const LEAST = 2;

/** One number over time, as bars. The one under the pointer, or the whole, is told above. */
export function Chart({ title, whole, points, show, tone = 'accent' }: { title: string; whole: string; points: Point[]; show: (value: number) => string; tone?: 'accent' | 'bad' }) {
  const [at, setAt] = useState<number | null>(null);
  const top = Math.max(...points.map((point) => point.value), 0);
  const picked = at === null ? undefined : points[at];
  return (
    <Card className="p-5">
      <h3 className="text-secondary text-fg-3">{title}</h3>
      <p className="mt-1 flex items-baseline justify-between gap-3 tabular-nums">
        <span className="text-section font-semibold">{picked ? show(picked.value) : whole}</span>
        <span className="truncate text-caption text-fg-3">{picked?.label}</span>
      </p>
      <svg
        viewBox={`0 0 ${points.length} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={`${title}: ${whole}; at most ${show(top)}`}
        className="mt-4 h-24 w-full touch-pan-y overflow-visible"
        onPointerMove={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          const place = Math.floor(((e.clientX - box.left) / box.width) * points.length);
          setAt(Math.min(Math.max(place, 0), points.length - 1));
        }}
        onPointerLeave={() => setAt(null)}
      >
        <rect width={points.length} height={HEIGHT} fill="transparent" />
        {points.map((point, i) => {
          const height = top > 0 && point.value > 0 ? Math.max(LEAST, (point.value / top) * HEIGHT) : 0;
          return (
            <rect
              key={i}
              x={i + 0.1}
              y={HEIGHT - height}
              width={0.8}
              height={height}
              className={classNames(tone === 'bad' ? 'fill-bad' : 'fill-accent', at !== null && at !== i && 'opacity-45')}
            />
          );
        })}
      </svg>
      <div className="mt-2 flex justify-between border-t border-line pt-2 text-caption text-fg-4">
        <span>{points[0]?.label}</span>
        <span>{points.at(-1)?.label}</span>
      </div>
    </Card>
  );
}
