// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Times and dates as the package writes them, in the host's language.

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

/** One of each formatter per language: making one is slow. */
function perLocale<Formatter>(make: (locale: string) => Formatter): (locale: string) => Formatter {
  const made = new Map<string, Formatter>();
  return (locale) => {
    const known = made.get(locale) ?? make(locale);
    made.set(locale, known);
    return known;
  };
}

const relative = perLocale((locale) => new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }));
const dates = perLocale((locale) => new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }));
const dateTimes = perLocale((locale) => new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' }));

export function ago(iso: string | null | undefined, now: number = Date.now(), locale = 'en', justNow = 'just now'): string {
  if (!iso) return '—';
  const seconds = Math.round((new Date(iso).getTime() - now) / 1000);
  for (const [unit, size] of steps) {
    if (Math.abs(seconds) >= size) return relative(locale).format(Math.round(seconds / size), unit);
  }
  return Math.abs(seconds) < JUST_NOW_SECONDS ? justNow : relative(locale).format(seconds, 'second');
}

export function date(iso: string, locale = 'en'): string {
  return dates(locale).format(new Date(iso));
}

export function dateTime(iso: string, locale = 'en'): string {
  return dateTimes(locale).format(new Date(iso));
}
