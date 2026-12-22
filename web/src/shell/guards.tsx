// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReactNode } from 'react';
import { ShieldOff } from 'lucide-react';
import { Empty } from '@/ui/empty';
import { hasRole, reviewsBans, useMe, usesAssets } from '@/features/session';
import { NotFoundPage } from './not-found';

export function RequireRole({ role, children }: { role: 'support' | 'admin'; children: ReactNode }) {
  const { data: user } = useMe();
  if (!hasRole(user, role)) {
    return <Empty icon={ShieldOff} title="No access">This page is for ROME VI staff.</Empty>;
  }
  return children;
}

/** The bans pages: admins, and the reviewers they chose. */
export function RequireReviewer({ children }: { children: ReactNode }) {
  const { data: user } = useMe();
  if (!reviewsBans(user)) return <Empty icon={ShieldOff} title="No access">This page is for ROME VI staff.</Empty>;
  return children;
}

/** A developers-only page (hosted assets, for now): anyone else sees the page an unknown address shows. */
export function RequireDeveloper({ children }: { children: ReactNode }) {
  const { data: user } = useMe();
  if (!usesAssets(user)) return <NotFoundPage />;
  return children;
}
