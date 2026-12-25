// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How long the list of downloads counts as fresh. */
const DOWNLOADS_STALE_MS = 120_000;

// Downloads: the launcher, game builds and the dedicated server, per channel and system.

export interface Release {
  id: string;
  product: 'launcher' | 'build' | 'client' | 'server' | 'mod';
  channel: 'release' | 'dev';
  platform: 'windows' | 'linux' | 'any';
  version: string;
  file_name: string;
  size: number;
  sha256: string;
  notes: string;
  published_at: string;
}

/** How a player installs it. */
export const MOD_GUIDE = 'https://docs.romevi.net/players/other-launchers';

export const downloadKeys = {
  downloads: ['downloads'] as const,
};

export function useDownloads() {
  return useQuery({ queryKey: downloadKeys.downloads, queryFn: ({ signal }) => api.get<Release[]>('/downloads', signal), staleTime: DOWNLOADS_STALE_MS });
}

/** `romevi.dll` of the newest mod on the Release channel. This address stays: mod sites link to it. */
export const FIRST_DLL = '/api/v1/downloads/romevi.dll';

/** A short-lived address of the release's file. */
export function downloadLink(id: string) {
  return api.get<{ url: string }>(`/downloads/${id}`);
}
