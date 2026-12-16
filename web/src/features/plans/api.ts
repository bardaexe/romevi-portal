// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How long the list of plans counts as fresh: it changes rarely. */
const PLANS_STALE_MS = 300_000;

// Plans: how many servers, slots and assets an account may have, and what it uses now.

export interface Plan {
  id: string;
  name: string;
  max_servers: number | null;
  max_assets: number | null;
  max_asset_bytes: number | null;
  max_slots: number | null;
  monthly_upvotes: number;
  price_cents: number;
}

export interface Subscription {
  plan: Plan;
  usage: { servers: number; assets: number; asset_bytes: number; online_servers: number };
}

export const planKeys = {
  subscription: ['subscription'] as const,
  plans: ['plans'] as const,
};

export function useSubscription() {
  return useQuery({ queryKey: planKeys.subscription, queryFn: ({ signal }) => api.get<Subscription>('/subscription', signal) });
}

export function usePlans() {
  return useQuery({ queryKey: planKeys.plans, queryFn: ({ signal }) => api.get<Plan[]>('/plans', signal), staleTime: PLANS_STALE_MS });
}
