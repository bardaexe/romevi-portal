// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api, upload } from '@/lib/api';
import { useMe, usesAssets } from '@/features/session';

// Assets: resources only the servers you pick may download, in numbered versions.

export interface Asset {
  id: string;
  name: string;
  description: string;
  created_at: string;
  updated_at: string;
  latest_version: number | null;
  server_ids: string[];
}

export interface AssetFile {
  path: string;
  size: number;
}

export interface AssetVersion {
  id: string;
  version: number;
  /** The owner's name for it ("1.2.0"); null: shown as v<version>. */
  label: string | null;
  notes: string;
  /** Withdrawn versions are not sent to servers. */
  withdrawn_at: string | null;
  size: number;
  sha256: string;
  files: AssetFile[];
  created_at: string;
}

export interface AssetDetail extends Asset {
  versions: AssetVersion[];
}

export const assetKeys = {
  assets: ['assets'] as const,
  asset: (id: string) => ['assets', id] as const,
};

/** The account's assets; asked for only when the account may use them (developers, for now). */
export function useAssets() {
  const { data: me } = useMe();
  return useQuery({ queryKey: assetKeys.assets, queryFn: ({ signal }) => api.get<Asset[]>('/assets', signal), enabled: usesAssets(me) });
}

export function useAsset(id: string) {
  return useQuery({ queryKey: assetKeys.asset(id), queryFn: ({ signal }) => api.get<AssetDetail>(`/assets/${id}`, signal) });
}

export function createAsset(name: string, description: string) {
  return api.post<Asset>('/assets', { name, description });
}

/** Uploads a resource zip as the asset's next version, with the owner's name for it and notes. */
export function uploadVersion(assetId: string, file: File, onProgress: (fraction: number) => void, fields: { version: string; notes: string }) {
  return upload<{ version: number }>(`/assets/${assetId}/versions`, file, onProgress, fields);
}

/** Withdraws a version (servers go back to the one before) or puts it back. */
export function setWithdrawn(assetId: string, versionId: string, withdrawn: boolean) {
  return api.patch(`/assets/${assetId}/versions/${versionId}`, { withdrawn });
}

/** The servers that may download the asset. */
export function assignServers(assetId: string, serverIds: string[]) {
  return api.put(`/assets/${assetId}/servers`, { server_ids: serverIds });
}

export function deleteAsset(assetId: string) {
  return api.delete(`/assets/${assetId}`);
}
