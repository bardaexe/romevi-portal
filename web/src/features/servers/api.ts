// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api, upload } from '@/lib/api';

/** How often your server list refreshes while shown. */
const SERVERS_REFRESH_MS = 20_000;
/** How often one server's page refreshes while shown (its status and players). */
const SERVER_REFRESH_MS = 15_000;

// The servers you own: their license keys, their pages, and how they are doing.

/** A label and value on a server's page, such as Discord and its invite. */
export interface Detail {
  label: string;
  value: string;
}

export interface Server {
  id: string;
  name: string;
  description: string;
  tags: string[];
  /** The server's country (ISO 3166-1 two-letter code), or empty. */
  region: string;
  details: Detail[];
  /** The logo, square. */
  icon_url: string | null;
  /** 5:1, across the top of the page. */
  banner_url: string | null;
  listed: boolean;
  license_prefix: string;
  license_rotated_at: string;
  upvotes: number;
  created_at: string;
  online: boolean;
  /** Online through the owner's relay: `address` and `port` are the relay's, null until the server names one that is up. */
  relayed: boolean;
  address: string | null;
  port: number | null;
  players: number | null;
  max_players: number | null;
  /** The name in the running server's server.cfg (sv_hostname): shown to the owner only. */
  hostname: string | null;
  game_mode: string | null;
  version: string | null;
  started_at: string | null;
  heartbeat_at: string | null;
  /** Online, and the portal reached it from the internet in the last three minutes: in the public list (if listed). */
  reachable: boolean;
  /** The portal's last successful check of the running server. */
  reachable_at: string | null;
  /** Why the portal's last check failed, such as `timed out`, `no answer on UDP`, `identity mismatch`, `private address` or `waiting for the relay`. */
  probe_error: string | null;
  /** The running server's key (64 hex), as it reported it; null while offline and for older servers. */
  key: string | null;
}

/** A server with its license key, which the API shows only when it makes one. */
export interface WithLicense {
  server: Server;
  license_key: string;
}

/** What the page's form sends: the name, the listing, and the page's own fields. */
export interface ServerPatch {
  name?: string;
  listed?: boolean;
  description?: string;
  tags?: string[];
  region?: string;
  details?: Detail[];
}

export type PictureKind = 'icon' | 'banner';

export const serverKeys = {
  servers: ['servers'] as const,
  server: (id: string) => ['servers', id] as const,
};

export function useServers() {
  return useQuery({
    queryKey: serverKeys.servers,
    queryFn: ({ signal }) => api.get<Server[]>('/servers', signal),
    // Status comes from heartbeats: keep it fresh while the page is open.
    refetchInterval: SERVERS_REFRESH_MS,
  });
}

export function useServer(id: string) {
  return useQuery({
    queryKey: serverKeys.server(id),
    queryFn: ({ signal }) => api.get<Server>(`/servers/${id}`, signal),
    enabled: id !== '',
    refetchInterval: SERVER_REFRESH_MS,
  });
}

export function createServer(fields: { name: string; listed: boolean }) {
  return api.post<WithLicense>('/servers', fields);
}

export function saveServer(id: string, patch: ServerPatch) {
  return api.patch<Server>(`/servers/${id}`, patch);
}

/** Makes a new license key; the old one stops at once. */
export function rotateLicense(id: string) {
  return api.post<WithLicense>(`/servers/${id}/license`);
}

export function deleteServer(id: string) {
  return api.delete(`/servers/${id}`);
}

export function uploadPicture(id: string, kind: PictureKind, file: File, onProgress: (fraction: number) => void) {
  return upload<Server>(`/servers/${id}/pictures/${kind}`, file, onProgress);
}

export function removePicture(id: string, kind: PictureKind) {
  return api.delete<Server>(`/servers/${id}/pictures/${kind}`);
}
