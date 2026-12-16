// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';
import type { Role } from '@/features/session';

// The admins' list of accounts: roles, plans and access.

export interface AdminUser {
  id: string;
  username: string;
  email: string | null;
  nickname: string;
  roles: Role[];
  plan_id: string;
  disabled: boolean;
  servers: number;
  avatar_url: string | null;
  created_at: string;
}

/** What an admin may change on an account; every change is in the audit log. */
export type AdminUserPatch = Partial<{ roles: Role[]; plan_id: string; disabled: boolean; remove_avatar: boolean }>;

export const adminKeys = {
  /** Every search of the list. */
  usersAll: ['admin-users'] as const,
  users: (query: string) => ['admin-users', query] as const,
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
