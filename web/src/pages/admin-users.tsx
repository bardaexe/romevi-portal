// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { RequireRole } from '@/layouts/guards';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Search } from 'lucide-react';
import { useState } from 'react';
import { Avatar } from '@/components/ui/avatar';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { SkeletonRows } from '@/components/ui/skeleton';
import { Checkbox, Switch } from '@/components/ui/switch';
import { PageHeader } from '@/layouts/app-shell';
import { api } from '@/lib/api';
import { date } from '@/lib/format';
import { useAdminUsers, useMe, usePlans } from '@/lib/queries';
import type { AdminUser, Role } from '@/lib/types';
import { useDebounced } from '@/lib/use-debounced';
import { useTitle } from '@/lib/use-title';

const roles: Role[] = ['developer', 'support', 'admin'];

function UserRow({ u, self }: { u: AdminUser; self: boolean }) {
  const queryClient = useQueryClient();
  const plans = usePlans();
  const update = useMutation({
    mutationFn: (patch: Partial<{ roles: Role[]; plan_id: string; disabled: boolean; remove_avatar: boolean }>) => api.patch(`/admin/users/${u.id}`, patch),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: ['admin-users'] }),
  });
  return (
    <div className="flex flex-col gap-3 px-5 py-4 lg:flex-row lg:items-center">
      <Avatar name={u.nickname} url={u.avatar_url} className="size-10" />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="font-medium">{u.nickname}</span>
          <span className="text-secondary text-fg-3">@{u.username}</span>
          {u.disabled && <Badge tone="danger">Disabled</Badge>}
        </div>
        <div className="mt-0.5 truncate text-secondary text-fg-3">
          {u.email ?? 'no email'} · {u.servers} server{u.servers === 1 ? '' : 's'} · joined {date(u.created_at)}
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-4">
        {roles.map((r) => (
          <label key={r} className="flex items-center gap-2 text-secondary text-fg-3 capitalize pointer-coarse:min-h-11">
            <Checkbox
              label={r}
              checked={u.roles.includes(r)}
              onCheckedChange={(on) => update.mutate({ roles: on ? [...u.roles, r] : u.roles.filter((x) => x !== r) })}
            />
            {r}
          </label>
        ))}
        <select
          aria-label="Plan"
          value={u.plan_id}
          onChange={(e) => update.mutate({ plan_id: e.target.value })}
          className="h-8 rounded-lg border border-line-2 bg-fill-1 px-2 text-secondary pointer-coarse:h-10"
        >
          {!plans.data?.some((p) => p.id === u.plan_id) && <option value={u.plan_id}>{u.plan_id}</option>}
          {plans.data?.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
        {u.avatar_url && (
          <Button variant="ghost" size="sm" loading={update.isPending} onClick={() => update.mutate({ remove_avatar: true })}>
            Remove picture
          </Button>
        )}
        <label className="flex items-center gap-2 text-secondary text-fg-3 pointer-coarse:min-h-11">
          <Switch checked={!u.disabled} disabled={self} onCheckedChange={(on) => update.mutate({ disabled: !on })} label="Enabled" />
          Enabled
        </label>
      </div>
    </div>
  );
}

export function AdminUsersPage() {
  return (
    <RequireRole role="admin">
      <AdminUsersPageInner />
    </RequireRole>
  );
}

function AdminUsersPageInner() {
  useTitle('Users');
  const { data: me } = useMe();
  const [q, setQ] = useState('');
  const users = useAdminUsers(useDebounced(q.trim(), 250));
  return (
    <>
      <PageHeader title="Users" description="Roles, plans and access. Every change is recorded in the audit log." />
      <div className="relative mb-4 max-w-sm">
        <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-fg-4" />
        <Input className="pl-9" placeholder="Username, email or nickname" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search users" />
      </div>
      {users.isPending ? (
        <SkeletonRows />
      ) : (
        <Card className="divide-y divide-line">
          {users.data?.map((u) => <UserRow key={u.id} u={u} self={u.id === me?.id} />)}
          {!users.data?.length && <p className="px-5 py-8 text-center text-body text-fg-3">No users match.</p>}
        </Card>
      )}
    </>
  );
}
