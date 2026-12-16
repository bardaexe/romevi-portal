// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How long the list of downloads counts as fresh. */
const DOWNLOADS_STALE_MS = 120_000;

// Downloads: the launcher, game builds and the dedicated server, per channel and system.

export interface Release {
  id: string;
  product: 'launcher' | 'build' | 'client' | 'server';
  channel: 'release' | 'beta' | 'alpha' | 'dev';
  platform: 'windows' | 'linux' | 'macos' | 'any';
  version: string;
  file_name: string;
  size: number;
  sha256: string;
  notes: string;
  published_at: string;
}

export const downloadKeys = {
  downloads: ['downloads'] as const,
};

export function useDownloads() {
  return useQuery({ queryKey: downloadKeys.downloads, queryFn: ({ signal }) => api.get<Release[]>('/downloads', signal), staleTime: DOWNLOADS_STALE_MS });
}

/** A short-lived address of the release's file. */
export function downloadLink(id: string) {
  return api.get<{ url: string }>(`/downloads/${id}`);
}
