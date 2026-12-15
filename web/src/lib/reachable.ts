// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { Server } from './types';

/**
 * Whether players can reach a server, as the portal last checked it. The portal connects to an online
 * server about once a minute; the public list shows only servers it reached.
 */
export type Reach = 'offline' | 'checking' | 'reachable' | 'unreachable';

export function reach(server: Pick<Server, 'online' | 'reachable' | 'probe_error'>): Reach {
  if (!server.online) return 'offline';
  if (server.reachable) return 'reachable';
  return server.probe_error ? 'unreachable' : 'checking';
}

