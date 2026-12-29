// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useState, type KeyboardEvent, type PointerEvent } from 'react';
import { Card } from '@/ui/card';
import { classNames } from '@/lib/class-names';
import { Hint } from './hint';

export interface Point {
  /** When, as the reader is told. */
  label: string;
  value: number;
}

const HEIGHT = 96;
/** What is not nothing rises at least this far, in the chart's own units. */
const LEAST = 2;
/** How far Page Up and Page Down go: a tenth of the chart. */
const LEAP = 10;

/** The outline over the points, each as wide as the time it stands for. */
function outline(points: Point[], top: number): string {
  const height = ({ value }: Point) => (top > 0 && value > 0 ? HEIGHT - Math.max(LEAST, (value / top) * HEIGHT) : HEIGHT);
  return points.map((point, i) => `${i ? 'V' : 'M0 '}${height(point).toFixed(2)}H${i + 1}`).join('');
}

/** Where a key goes from the point `at`, of `count`; null for a key that goes nowhere. */
export function keyed(key: string, at: number, count: number): number | null {
  const leap = Math.max(1, Math.round(count / LEAP));
  const step: Record<string, number> = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1, PageDown: -leap, PageUp: leap, Home: -count, End: count };
  const by = step[key];
  return by === undefined ? null : Math.min(Math.max(at + by, 0), count - 1);
}

interface Drawing {
  title: string;
  hint?: string;
  /** What is told while nobody looks at one point. */
  whole: string;
  points: Point[];
  show: (value: number) => string;
  tone?: 'accent' | 'bad';
}

/** One number over time. The point under the pointer or the arrow keys, or else the whole, is told above. */
export function Chart({ title, hint, whole, points, show, tone = 'accent' }: Drawing) {
  const [at, setAt] = useState<number | null>(null);
  const top = Math.max(...points.map((point) => point.value), 0);
  const last = points.length - 1;
  const picked = at === null ? undefined : points[at];
  const line = outline(points, top);
  const point = (e: PointerEvent) => {
    const box = e.currentTarget.getBoundingClientRect();
    const place = Math.floor(((e.clientX - box.left) / box.width) * points.length);
    setAt(Math.min(Math.max(place, 0), last));
  };
  const press = (e: KeyboardEvent) => {
    const next = e.key === 'Escape' ? null : keyed(e.key, at ?? points.length, points.length);
    if (next === null && e.key !== 'Escape') return;
    e.preventDefault();
    setAt(next);
  };
  return (
    <Card className="p-5">
      <h3 className="text-secondary text-fg-3">
        {title} {hint && <Hint about={title}>{hint}</Hint>}
      </h3>
      <p className="mt-1 flex items-baseline justify-between gap-3 tabular-nums">
        <span className="text-section font-semibold">{picked ? show(picked.value) : whole}</span>
        <span className="truncate text-caption text-fg-3">{picked?.label}</span>
      </p>
      <svg
        viewBox={`0 0 ${points.length} ${HEIGHT}`}
        preserveAspectRatio="none"
        role="slider"
        tabIndex={0}
        aria-label={title}
        aria-valuemin={0}
        aria-valuemax={last}
        aria-valuenow={at ?? last}
        aria-valuetext={picked ? `${picked.label}: ${show(picked.value)}` : `${whole}; at most ${show(top)}`}
        className={classNames('mt-4 h-24 w-full touch-pan-y overflow-visible rounded-sm', tone === 'bad' ? 'text-bad' : 'text-accent')}
        onPointerDown={point}
        onPointerMove={point}
        onPointerLeave={() => setAt(null)}
        onKeyDown={press}
        onBlur={() => setAt(null)}
      >
        <rect width={points.length} height={HEIGHT} fill="transparent" />
        <path d={`${line}V${HEIGHT}H0Z`} fill="currentColor" fillOpacity={0.22} />
        <path d={line} fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
        {at !== null && <path d={`M${at + 0.5} 0V${HEIGHT}`} className="stroke-fg-2" strokeWidth={1} vectorEffect="non-scaling-stroke" />}
      </svg>
      <div className="mt-2 flex justify-between border-t border-line pt-2 text-caption text-fg-4">
        <span>{points[0]?.label}</span>
        <span>{points.at(-1)?.label}</span>
      </div>
    </Card>
  );
}
