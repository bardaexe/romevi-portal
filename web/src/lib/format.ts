// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

const units = ['B', 'KB', 'MB', 'GB', 'TB'];
/** Bytes in a KB, KB in an MB, and so on. */
const UNIT_STEP = 1024;

export function bytes(size: number): string {
  if (!Number.isFinite(size) || size < 0) return '—';
  let value = size;
  let unit = 0;
  while (value >= UNIT_STEP && unit < units.length - 1) {
    value /= UNIT_STEP;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${units[unit]}`;
}

const relative = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });
const steps: [Intl.RelativeTimeFormatUnit, number][] = [
  ['year', 31_536_000],
  ['month', 2_592_000],
  ['week', 604_800],
  ['day', 86_400],
  ['hour', 3_600],
  ['minute', 60],
];

/** Closer than this, a time reads "just now". */
const JUST_NOW_SECONDS = 10;

export function ago(iso: string | null | undefined, now: number = Date.now()): string {
  if (!iso) return '—';
  const seconds = Math.round((new Date(iso).getTime() - now) / 1000);
  for (const [unit, size] of steps) {
    if (Math.abs(seconds) >= size) return relative.format(Math.round(seconds / size), unit);
  }
  return Math.abs(seconds) < JUST_NOW_SECONDS ? 'just now' : relative.format(seconds, 'second');
}

const dateFormat = new Intl.DateTimeFormat('en', { dateStyle: 'medium' });
const dateTimeFormat = new Intl.DateTimeFormat('en', { dateStyle: 'medium', timeStyle: 'short' });

export function date(iso: string): string {
  return dateFormat.format(new Date(iso));
}

export function dateTime(iso: string): string {
  return dateTimeFormat.format(new Date(iso));
}

const CENTS_PER_DOLLAR = 100;

export function price(cents: number): string {
  if (cents === 0) return 'Free';
  return new Intl.NumberFormat('en', { style: 'currency', currency: 'USD' }).format(cents / CENTS_PER_DOLLAR);
}

/** `what` is plural; one drops the trailing "s" ("1 server"). */
export function limit(value: number | null, what: string): string {
  if (value === null) return `Unlimited ${what}`;
  return `${value} ${value === 1 ? what.replace(/s$/, '') : what}`;
}

/** A browser and system from a user-agent string, roughly: for the sessions list. */
export function device(userAgent: string | null): string {
  if (!userAgent) return 'Unknown device';
  const browser = /Edg\//.test(userAgent)
    ? 'Edge'
    : /OPR\//.test(userAgent)
      ? 'Opera'
      : /Firefox\//.test(userAgent)
        ? 'Firefox'
        : /Chrome\//.test(userAgent)
          ? 'Chrome'
          : /Safari\//.test(userAgent)
            ? 'Safari'
            : 'Browser';
  const os = /Windows/.test(userAgent)
    ? 'Windows'
    : /Android/.test(userAgent)
      ? 'Android'
      : /iPhone|iPad/.test(userAgent)
        ? 'iOS'
        : /Mac OS X/.test(userAgent)
          ? 'macOS'
          : /Linux/.test(userAgent)
            ? 'Linux'
            : '';
  return os ? `${browser} on ${os}` : browser;
}
