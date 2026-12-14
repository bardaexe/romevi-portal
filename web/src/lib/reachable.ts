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

/** Whether a server of this session protocol (its `version`) is reached over QUIC on one UDP port: 17 and later. */
export function overUdp(version: string | null): boolean {
  const protocol = /^\s*(\d+)\s*$/.exec(version ?? '');
  return protocol !== null && Number(protocol[1]) >= 17;
}
