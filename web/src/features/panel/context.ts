// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { createContext, useContext } from 'react';
import type { Overview, Right } from './types';

/** The server whose panel is open, for every part of it. */
export const PanelServer = createContext<Overview | null>(null);

export function usePanel(): Overview {
  const overview = useContext(PanelServer);
  if (!overview) throw new Error('outside a server panel');
  return overview;
}

/** Why someone cannot use a part of the panel now; null when they can. */
export type Barrier = 'right' | 'away' | 'old' | 'forbidden' | 'down';

/**
 * What keeps the one who looks from a part that needs `right`. A part that needs the `running` server is
 * closed while only its keeper is there.
 */
export function barrier(overview: Overview, right: Right, running: boolean): Barrier | null {
  if (!overview.rights.includes(right)) return 'right';
  const part = overview.server ?? overview.keeper;
  if (!part) return 'away';
  if (!part.current) return 'old';
  if (!part.allowed.includes(right)) return 'forbidden';
  if (running && !overview.server) return 'down';
  return null;
}
