// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';
import type { Detail } from '@/features/servers';

/** How often the public server list, the network's numbers and a server's page refresh while shown: a server's own heartbeat, the most often they change. */
const REFRESH_MS = 30_000;

// The public server list and each listed server's page, as players see them.

export interface Listing {
  id: string;
  name: string;
  description: string;
  tags: string[];
  owner: string;
  owner_id: string;
  address: string;
  port: number;
  players: number;
  max_players: number;
  game_mode: string;
  version: string;
  /** The server key (64 hex) players connect with; null for older servers. */
  key: string | null;
  upvotes: number;
  /** Only players on the server's whitelist get in. */
  whitelisted: boolean;
  online_since: string;
  /** The server's icon, the only picture the list carries. */
  icon_url: string | null;
  /** The server's country (ISO 3166-1 two-letter code), or empty. */
  region: string;
}

export interface ListingPage {
  total: number;
  servers: Listing[];
}

/** A server's public page: what its owner set, and how it is doing. */
export interface ServerPage {
  id: string;
  name: string;
  owner: string;
  owner_id: string;
  description: string;
  tags: string[];
  /** The server's country (ISO 3166-1 two-letter code), or empty. */
  region: string;
  details: Detail[];
  upvotes: number;
  /** Only players on the server's whitelist get in. */
  whitelisted: boolean;
  online: boolean;
  address: string | null;
  port: number | null;
  players: number | null;
  max_players: number | null;
  version: string | null;
  /** The server key (64 hex) players connect with, while online; null for older servers. */
  key: string | null;
  online_since: string | null;
  peak_24h: number;
  icon_url: string | null;
  banner_url: string | null;
}

export const browseKeys = {
  publicServers: ['public-servers'] as const,
  publicStats: ['public-stats'] as const,
  serverPage: (id: string) => ['server-page', id] as const,
};

export function usePublicServers() {
  return useQuery({
    queryKey: browseKeys.publicServers,
    queryFn: ({ signal }) => api.get<ListingPage>('/public/servers?limit=500', signal),
    refetchInterval: REFRESH_MS,
  });
}

export function usePublicStats() {
  return useQuery({
    queryKey: browseKeys.publicStats,
    queryFn: ({ signal }) => api.get<{ servers: number; players: number }>('/public/stats', signal),
    refetchInterval: REFRESH_MS,
  });
}

export function useServerPage(id: string) {
  return useQuery({
    queryKey: browseKeys.serverPage(id),
    queryFn: ({ signal }) => api.get<ServerPage>(`/public/servers/${id}/page`, signal),
    enabled: id !== '',
    refetchInterval: REFRESH_MS,
  });
}
