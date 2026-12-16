// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Search } from 'lucide-react';
import { useState } from 'react';
import { Avatar } from '@/ui/avatar';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Input } from '@/ui/input';
import { SkeletonRows } from '@/ui/skeleton';
import { Checkbox, Switch } from '@/ui/switch';
import { PageHeader } from '@/shell/page-header';
import { date } from '@/lib/format';
import { useDebounced } from '@/lib/use-debounced';
import { useTitle } from '@/lib/use-title';
import { usePlans } from '@/features/plans';
import { useMe, type Role } from '@/features/session';
import { adminKeys, updateUser, useAdminUsers, type AdminUser, type AdminUserPatch } from '../api';

/** How long typing must pause before the user search runs. */
const SEARCH_DEBOUNCE_MS = 250;

const roles: Role[] = ['developer', 'support', 'admin'];

function UserRow({ user, self }: { user: AdminUser; self: boolean }) {
  const queryClient = useQueryClient();
  const plans = usePlans();
  const update = useMutation({
    mutationFn: (patch: AdminUserPatch) => updateUser(user.id, patch),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: adminKeys.usersAll }),
  });
  return (
    <div className="flex flex-col gap-3 px-5 py-4 lg:flex-row lg:items-center">
      <Avatar name={user.nickname} url={user.avatar_url} className="size-10" />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="font-medium">{user.nickname}</span>
          <span className="text-secondary text-fg-3">@{user.username}</span>
          {user.disabled && <Badge tone="danger">Disabled</Badge>}
        </div>
        <div className="mt-0.5 truncate text-secondary text-fg-3">
          {user.email ?? 'no email'} · {user.servers} server{user.servers === 1 ? '' : 's'} · joined {date(user.created_at)}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-4">
        {roles.map((role) => (
          <label key={role} className="flex items-center gap-2 text-secondary text-fg-3 capitalize pointer-coarse:min-h-11">
            <Checkbox
              label={role}
              checked={user.roles.includes(role)}
              onCheckedChange={(on) => update.mutate({ roles: on ? [...user.roles, role] : user.roles.filter((held) => held !== role) })}
            />
            {role}
          </label>
        ))}
        <select
          aria-label="Plan"
          value={user.plan_id}
          onChange={(e) => update.mutate({ plan_id: e.target.value })}
          className="h-8 rounded-lg border border-line-2 bg-fill-1 px-2 text-secondary pointer-coarse:h-10"
        >
          {!plans.data?.some((plan) => plan.id === user.plan_id) && <option value={user.plan_id}>{user.plan_id}</option>}
          {plans.data?.map((plan) => (
            <option key={plan.id} value={plan.id}>
              {plan.name}
            </option>
          ))}
        </select>
        {user.avatar_url && (
          <Button variant="ghost" size="sm" loading={update.isPending} onClick={() => update.mutate({ remove_avatar: true })}>
            Remove picture
          </Button>
        )}
        <label className="flex items-center gap-2 text-secondary text-fg-3 pointer-coarse:min-h-11">
          <Switch checked={!user.disabled} disabled={self} onCheckedChange={(on) => update.mutate({ disabled: !on })} label="Enabled" />
          Enabled
        </label>
      </div>
    </div>
  );
}

/** Every account, searchable (the router lets only admins in). */
export function AdminUsersPage() {
  useTitle('Users');
  const { data: me } = useMe();
  const [query, setQuery] = useState('');
  const users = useAdminUsers(useDebounced(query.trim(), SEARCH_DEBOUNCE_MS));
  return (
    <>
      <PageHeader title="Users" description="Roles, plans and access. Every change is recorded in the audit log." />
      <div className="relative mb-4 max-w-sm">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
        <Input className="pl-9" placeholder="Username, email or nickname" value={query} onChange={(e) => setQuery(e.target.value)} aria-label="Search users" />
      </div>
      {users.isPending ? (
        <SkeletonRows />
      ) : (
        <Card className="divide-y divide-line">
          {users.data?.map((user) => <UserRow key={user.id} user={user} self={user.id === me?.id} />)}
          {!users.data?.length && <p className="px-5 py-8 text-center text-body text-fg-3">No users match.</p>}
        </Card>
      )}
    </>
  );
}
