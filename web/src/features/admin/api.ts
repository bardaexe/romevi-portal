// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';
import type { Role } from '@/features/session';

// The admins' list of accounts: roles and access.

export interface AdminUser {
  id: string;
  username: string;
  email: string | null;
  nickname: string;
  roles: Role[];
  disabled: boolean;
  servers: number;
  avatar_url: string | null;
  created_at: string;
}

/** What an admin may change on an account; every change is in the audit log. */
export type AdminUserPatch = Partial<{ roles: Role[]; disabled: boolean; remove_avatar: boolean }>;

export const adminKeys = {
  /** Every search of the list. */
  usersAll: ['admin-users'] as const,
  users: (query: string) => ['admin-users', query] as const,
  collecting: ['admin-guard-collecting'] as const,
  lists: ['admin-guard-lists'] as const,
  stored: (account: string) => ['admin-guard-stored', account] as const,
};

export function useAdminUsers(query: string) {
  return useQuery({
    queryKey: adminKeys.users(query),
    queryFn: ({ signal }) => api.get<AdminUser[]>(`/admin/users${query ? `?q=${encodeURIComponent(query)}` : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}

export function updateUser(id: string, patch: AdminUserPatch) {
  return api.patch(`/admin/users/${id}`, patch);
}

/** What the anti-cheat may read about a player's PC. */
export interface Switches {
  pc_check: boolean;
  identifiers: boolean;
}

/** The switches, and the version of the privacy page they were last switched on under. */
export interface Collecting extends Switches {
  privacy_text: string | null;
}

export function useCollecting() {
  return useQuery({
    queryKey: adminKeys.collecting,
    queryFn: ({ signal }) => api.get<Collecting>('/admin/guard/collecting', signal),
  });
}

/** Sets both. One goes on only while the live privacy page names it; the portal checks that. */
export function setCollecting(switches: Switches) {
  return api.post('/admin/guard/collecting', switches);
}

/** Entries of one kind: how many, from when to when, and how long one is kept. */
export interface Held {
  count: number;
  first: string | null;
  last: string | null;
  kept_days: number;
}

/** What the anti-cheat service stores about an account. Never the values themselves. */
export interface Stored {
  plays: {
    from: string;
    to: string;
    platform: string;
    level: string;
    /** `reason` null: the PC passed. */
    pc_check: { reason: string | null; windows: Record<string, boolean | number | null>; tpm_maker: string | null } | null;
  }[];
  plays_kept_days: number;
  join_tickets: Held;
  addresses: Held;
  pcs: Held;
  identifiers: number;
  passes: { given_at: string; until: string }[];
  passes_kept_days: number;
  bans: { number: number; kind: 'global' | 'server'; server_id: string | null; reason: string; since: string; until: string | null; lifted_at: string | null }[];
  appeals: { number: number; ban_number: number; body: string; created_at: string; reply: string | null; decided_at: string | null }[];
}

/** Each fetch is a look that the audit log records: it is fetched once, and not again on its own. */
export function useStored(account: string) {
  return useQuery({
    queryKey: adminKeys.stored(account),
    queryFn: ({ signal }) => api.get<Stored>(`/admin/guard/accounts/${encodeURIComponent(account)}/stored`, signal),
    staleTime: Infinity,
    refetchOnWindowFocus: false,
  });
}

/** A list the service keeps. What it is called, what an entry consists of and what one says come from the service. */
export interface ServiceList {
  name: string;
  title: string;
  text: string;
  fields: { name: string; label: string }[];
  entries: { key: string; title: string; text: string; added_at: string }[];
}

export function useServiceLists() {
  return useQuery({
    queryKey: adminKeys.lists,
    queryFn: ({ signal }) => api.get<ServiceList[]>('/admin/guard/lists', signal),
  });
}

export function addToList(list: string, entry: Record<string, string>) {
  return api.post(`/admin/guard/lists/${encodeURIComponent(list)}`, entry);
}

export function removeFromList(list: string, key: string) {
  return api.post(`/admin/guard/lists/${encodeURIComponent(list)}/${encodeURIComponent(key)}/remove`, {});
}
