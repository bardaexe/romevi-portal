// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Link } from 'react-router';
import type { Names } from '../api';
import { short } from '../words';

/** An account the service names by its id: its username while it exists, else the id's start. */
export function Person({ id, names }: { id: string | null; names: Names }) {
  if (!id) return <span className="text-fg-4">Nobody</span>;
  const username = names.accounts[id];
  if (!username) return <span className="font-mono text-fg-3" title={id}>{short(id)}</span>;
  return (
    <Link to={`/u/${username}`} className="font-medium text-fg hover:text-accent-fg">
      @{username}
    </Link>
  );
}
