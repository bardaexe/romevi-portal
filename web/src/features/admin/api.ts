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
