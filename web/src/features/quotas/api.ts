// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

// Quotas: the caps every account has (free, the same for everyone), and what it uses now.

export interface Quotas {
  limits: { servers: number; upload_bytes: number };
  usage: { servers: number; assets: number; asset_bytes: number; online_servers: number };
}

export const quotaKeys = {
  quotas: ['quotas'] as const,
};

export function useQuotas() {
  return useQuery({ queryKey: quotaKeys.quotas, queryFn: ({ signal }) => api.get<Quotas>('/quotas', signal) });
}
