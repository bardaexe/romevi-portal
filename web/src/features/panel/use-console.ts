// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useCallback, useEffect, useState } from 'react';
import { order } from './api';
import type { Line } from './types';

/** How long the server may hold a request for new lines: its own limit. */
const HELD_MS = 20_000;
/** The wait after a request that failed. */
const AGAIN_MS = 3_000;
/** The most lines kept on the page. */
const MOST_LINES = 2_000;

export interface Shown extends Line {
  /** Its place in the order the page got them. */
  key: number;
}

let next = 0;
const numbered = (lines: Line[]): Shown[] => lines.map((line) => ({ ...line, key: next++ }));

/** The server's log as it comes, and a way to add lines of the page's own (a command's answer). */
export function useConsole(id: string, connected: boolean) {
  const [lines, setLines] = useState<Shown[]>([]);
  const add = useCallback((more: Line[]) => {
    if (more.length) setLines((before) => [...before, ...numbered(more)].slice(-MOST_LINES));
  }, []);
  useEffect(() => {
    if (!connected) return;
    const stop = new AbortController();
    const follow = async () => {
      let cursor = '';
      while (!stop.signal.aborted) {
        try {
          const batch = await order<{ lines: Line[]; cursor: string }>(id, 'console.lines', { cursor, wait_ms: cursor ? HELD_MS : 0 }, stop.signal);
          if (stop.signal.aborted) return;
          // The first answer has the last lines there are: they take the place of those shown before.
          if (cursor) add(batch.lines);
          else setLines(numbered(batch.lines));
          cursor = batch.cursor;
        } catch {
          await new Promise((resolve) => setTimeout(resolve, AGAIN_MS));
        }
      }
    };
    void follow();
    return () => stop.abort();
  }, [id, connected, add]);
  return { lines, add };
}
