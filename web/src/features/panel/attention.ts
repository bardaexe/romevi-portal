// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Line, Resources } from './types';

/** Scripts that take more than this of a second, every second, are worth a look: they share one core. */
const SLOW_MICROS = 50_000;
/** From this share of the memory it may have, a resource is close to failing. */
const MEMORY_FULL = 0.9;

export const isSlow = (microsPerSecond: number | null) => (microsPerSecond ?? 0) > SLOW_MICROS;
export const isNearlyFull = (bytes: number, limit: number) => limit > 0 && bytes / limit > MEMORY_FULL;

export type Trouble = { name: string } & ({ why: 'failed'; error: string | null } | { why: 'slow'; micros: number } | { why: 'memory'; share: number });

/** The resources that failed, are slow or run out of memory, the gravest first. */
export function troubles({ resources, figures }: Resources): Trouble[] {
  const failed = resources.filter(({ state }) => state === 'failed').map(({ name, error }): Trouble => ({ name, why: 'failed', error }));
  const full = (figures?.resources ?? [])
    .filter((load) => isNearlyFull(load.memoryBytes, load.memoryLimitBytes))
    .map((load): Trouble => ({ name: load.name, why: 'memory', share: load.memoryBytes / load.memoryLimitBytes }));
  const slow = resources
    .filter(({ state, script_micros_per_second: micros }) => state === 'running' && isSlow(micros))
    .map(({ name, script_micros_per_second: micros }): Trouble => ({ name, why: 'slow', micros: micros ?? 0 }));
  return [...failed, ...full, ...slow];
}

/** `lines`, newest first, with those that say the same as one: a script that fails every second fills no list. */
export function together(lines: Line[]): { line: Line; times: number }[] {
  const found = new Map<string, { line: Line; times: number }>();
  for (const line of lines) {
    const known = found.get(line.message);
    if (known) known.times += 1;
    else found.set(line.message, { line, times: 1 });
  }
  return [...found.values()];
}
