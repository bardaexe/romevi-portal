// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronRight } from 'lucide-react';
import { Link } from 'react-router';
import { Card } from '@/ui/card';
import { LiveDot } from '@/ui/badge';
import { useSharedServers } from '../api';

/** The servers other people let you help with; nothing without any. */
export function SharedServers() {
  const { data: servers } = useSharedServers();
  if (!servers?.length) return null;
  return (
    <section className="mt-10">
      <h2 className="mb-3 text-lead font-semibold text-fg">Shared with you</h2>
      <Card className="divide-y divide-line overflow-hidden">
        {servers.map((server) => (
          <Link key={server.id} to={`/servers/${server.id}/panel`} className="group flex items-center gap-4 px-5 py-4 transition-colors duration-150 hover:bg-fill-1">
            <LiveDot live={server.online} />
            <div className="min-w-0 flex-1">
              <div className="truncate font-medium">{server.name}</div>
              <div className="mt-0.5 truncate text-secondary text-fg-3">
                {server.online ? 'Online' : 'Offline'} · {server.owner}’s server
              </div>
            </div>
            <ChevronRight className="size-4 text-fg-4 transition-colors group-hover:text-fg-3" />
          </Link>
        ))}
      </Card>
    </section>
  );
}
