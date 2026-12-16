// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { ShieldOff } from 'lucide-react';
import { Empty } from '@/components/ui/empty';
import { hasRole, useMe } from '@/lib/queries';

export function RequireRole({ role, children }: { role: 'support' | 'admin'; children: ReactNode }) {
  const { data: user } = useMe();
  if (!hasRole(user, role)) {
    return <Empty icon={ShieldOff} title="No access">This page is for ROME VI staff.</Empty>;
  }
  return children;
}
