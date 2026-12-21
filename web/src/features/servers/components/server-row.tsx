// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { ChevronRight, Users } from 'lucide-react';
import { Link } from 'react-router';
import { ago } from '@/lib/format';
import { Badge, LiveDot } from '@/ui/badge';
import type { Server } from '../api';
import { reach } from '../reach';

/** One of your servers in a list: whether it runs, where, and who is on it. */
export function ServerRow({ server }: { server: Server }) {
  return (
    <Link to={`/servers/${server.id}`} className="group flex items-center gap-4 px-5 py-4 transition-colors duration-150 hover:bg-fill-1">
      <LiveDot live={server.online} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate font-medium">{server.name}</span>
          {reach(server) === 'unreachable' && <Badge tone="warn">Not reachable</Badge>}
          {!server.listed && <Badge>Unlisted</Badge>}
        </div>
        <div className="mt-0.5 truncate text-secondary text-fg-3">
          {server.online ? (
            <span className="tabular-nums">
              {server.address === null ? 'Waiting for the relay' : `${server.relayed ? 'Relay ' : ''}${server.address}:${server.port}`} · {server.game_mode || 'game'} · up {ago(server.started_at).replace(' ago', '')}
            </span>
          ) : (
            <>Offline · key {server.license_prefix}</>
          )}
        </div>
      </div>
      {server.online && (
        <span className="tabular-nums hidden items-center gap-1.5 text-body text-fg-3 sm:flex">
          <Users className="size-3.5" />
          {server.players}/{server.max_players}
        </span>
      )}
      <ChevronRight className="size-4 text-fg-4 transition-colors group-hover:text-fg-3" />
    </Link>
  );
}
