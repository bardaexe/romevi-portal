// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link } from 'react-router';
import { hasRole, useMe } from '@/features/session';

/** Leads to what is stored about an account; only admins may see it. */
export function StoredLink({ account }: { account: string | null }) {
  const admin = hasRole(useMe().data, 'admin');
  if (!account || !admin) return null;
  return (
    <Link to={`/admin/users/${account}/stored`} className="text-secondary font-medium text-accent-fg hover:underline">
      What is stored
    </Link>
  );
}
