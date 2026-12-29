// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Point } from './components/chart';
import type { Bucket } from './types';

const HOUR_MS = 3_600_000;
const DAY_MS = 24 * HOUR_MS;
/** Up to this many days the API answers by the hour, beyond them by the day. */
export const DAYS_BY_HOUR = 7;

const hours = new Intl.DateTimeFormat('en', { weekday: 'short', hour: '2-digit', minute: '2-digit', hour12: false });
const dates = new Intl.DateTimeFormat('en', { day: 'numeric', month: 'short', timeZone: 'UTC' });

const EMPTY: Omit<Bucket, 'at'> = {
  seconds: 0,
  player_seconds: 0,
  players_max: 0,
  joined: 0,
  left_quit: 0,
  left_crashed: 0,
  left_launcher: 0,
  left_lost: 0,
  answers: 0,
  answer_micros: 0,
  script_millis: 0,
  memory_max: 0,
  crashes: 0,
};

/** Every hour or day of the last `days`, those without anything too: a time the server was down is a gap. */
export function filled(buckets: Bucket[], days: number, now: number): Bucket[] {
  const step = days <= DAYS_BY_HOUR ? HOUR_MS : DAY_MS;
  const known = new Map(buckets.map((bucket) => [Math.floor(Date.parse(bucket.at) / step), bucket]));
  const last = Math.floor(now / step);
  const count = Math.round((days * DAY_MS) / step);
  return Array.from({ length: count }, (_, i) => {
    const place = last - count + 1 + i;
    return known.get(place) ?? { at: new Date(place * step).toISOString(), ...EMPTY };
  });
}

/** `buckets` as a chart draws them. */
export function points(buckets: Bucket[], days: number, value: (bucket: Bucket) => number): Point[] {
  const names = days <= DAYS_BY_HOUR ? hours : dates;
  return buckets.map((bucket) => ({ label: names.format(new Date(bucket.at)), value: value(bucket) }));
}

export const sum = (buckets: Bucket[], value: (bucket: Bucket) => number) => buckets.reduce((total, bucket) => total + value(bucket), 0);

/** `a` for each `b`; 0 without any. */
export const per = (a: number, b: number) => (b > 0 ? a / b : 0);
