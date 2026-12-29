// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

const SECONDS_PER_MINUTE = 60;
const MINUTES_PER_HOUR = 60;
const HOURS_PER_DAY = 24;

/** How long something lasted: `3 d 4 h`, `4 h 12 min`, `12 min`, `40 s`. */
export function lasted(seconds: number): string {
  if (seconds < SECONDS_PER_MINUTE) return `${Math.floor(seconds)} s`;
  const minutes = Math.floor(seconds / SECONDS_PER_MINUTE);
  if (minutes < MINUTES_PER_HOUR) return `${minutes} min`;
  const hours = Math.floor(minutes / MINUTES_PER_HOUR);
  if (hours < HOURS_PER_DAY) return joined(hours, 'h', minutes % MINUTES_PER_HOUR, 'min');
  return joined(Math.floor(hours / HOURS_PER_DAY), 'd', hours % HOURS_PER_DAY, 'h');
}

const joined = (large: number, largeUnit: string, small: number, smallUnit: string) => (small ? `${large} ${largeUnit} ${small} ${smallUnit}` : `${large} ${largeUnit}`);

/** Unix seconds as the portal's dates are written. */
export const iso = (unixSeconds: number) => new Date(unixSeconds * 1000).toISOString();

/** A share of 1 in per cent; small ones with a digit more. */
export function percent(share: number): string {
  const value = share * 100;
  return `${value > 0 && value < 10 ? value.toFixed(1) : Math.round(value)} %`;
}

export const millis = (value: number) => `${value < 10 ? value.toFixed(2) : value.toFixed(0)} ms`;

/** Microseconds: `0.42 ms`, `61 ms`, `3.2 s`, `4 min`. */
export function micros(value: number): string {
  const seconds = value / 1_000_000;
  if (seconds < 1) return millis(value / 1000);
  return seconds < SECONDS_PER_MINUTE ? `${seconds.toFixed(1)} s` : lasted(seconds);
}

const counts = new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 });
/** A count, short: `950`, `12.4K`. */
export const count = (value: number) => counts.format(value);

export const plural = (count: number, one: string, many = `${one}s`) => `${count} ${count === 1 ? one : many}`;
