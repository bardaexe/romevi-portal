// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import { Card, CardBody, CardHeader } from '@/ui/card';
import { ago } from '@/lib/format';
import type { Server } from '../api';
import { reach } from '../reach';

/** The game port a server listens on when it names none. */
const DEFAULT_GAME_PORT = 46060;

/** Why an online server is not in the list, and how to fix it. Nothing while it is offline or reachable. */
function Reachability({ server }: { server: Server }) {
  const state = reach(server);
  if (state === 'checking') {
    return <p className="mt-5 text-secondary text-fg-3">Checking that players can reach it from the internet…</p>;
  }
  if (state !== 'unreachable') return null;
  if (server.relayed) return <RelayAdvice server={server} />;
  const port = server.port ?? DEFAULT_GAME_PORT;
  return (
    <div role="status" className="mt-5 flex gap-2.5 rounded-lg border border-warn/20 bg-warn/8 px-3 py-2.5 text-secondary leading-relaxed text-warn">
      <TriangleAlert className="mt-0.5 size-4 shrink-0" />
      <div className="flex min-w-0 flex-col gap-2">
        <p className="font-medium">
          Not reachable from the internet, so {server.listed ? 'it is not in the server list' : 'players cannot join it'}: {server.probe_error}.
        </p>
        {server.probe_error === 'identity mismatch' ? (
          <p>
            Something answered on port {port} with another server key than the one your server reported. Make sure no other ROME VI server runs on that
            address and port; if you just restarted the server, wait for the next check.
          </p>
        ) : (
          <p>
            Open UDP port {port} in the server's firewall, in your router (port forwarding, if you host at home) and in your hosting provider's firewall,
            and listen on <code className="font-mono">0.0.0.0</code>: write <code className="font-mono break-all">listen = "0.0.0.0:{port}"</code> under{' '}
            <code className="font-mono">[network]</code> in <code className="font-mono">server.toml</code>. Some providers filter UDP unless you allow it.
          </p>
        )}
        <p>A VPN on the server's PC usually blocks incoming players: turn it off, or forward the port through the VPN.</p>
        <p className="text-fg-3">The portal checks again about once a minute.</p>
      </div>
    </div>
  );
}

/** Why a server behind its owner's relay is not in the list yet, and what to check. */
function RelayAdvice({ server }: { server: Server }) {
  const waiting = server.address === null;
  return (
    <div role="status" className="mt-5 flex gap-2.5 rounded-lg border border-warn/20 bg-warn/8 px-3 py-2.5 text-secondary leading-relaxed text-warn">
      <TriangleAlert className="mt-0.5 size-4 shrink-0" />
      <div className="flex min-w-0 flex-col gap-2">
        <p className="font-medium">
          {waiting ? 'Waiting for your relay' : `Your relay at ${server.address}:${server.port} did not let the portal through`}, so{' '}
          {server.listed ? 'it is not in the server list' : 'players cannot join it'}: {server.probe_error}.
        </p>
        {waiting ? (
          <p>
            The server has not linked to a relay yet. Type <code className="font-mono">relays</code> in its console to see why: the secret in{' '}
            <code className="font-mono">secrets.toml</code> and in the relay's <code className="font-mono">relay.toml</code> must be the same, and the relay's link port
            must be open.
          </p>
        ) : (
          <p>Open the relay's players' port (UDP) in the relay machine's firewall and in its provider's firewall.</p>
        )}
        <p className="text-fg-3">The portal checks again about once a minute.</p>
      </div>
    </div>
  );
}

/** Where players connect: the server's own address, or its relay's. */
function address(server: Server): string {
  if (!server.online || server.address === null) return '—';
  return `${server.address}:${server.port}`;
}

function Stat({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt className="text-caption text-fg-3">{label}</dt>
      <dd className="tabular-nums mt-1 truncate text-body">{children}</dd>
    </div>
  );
}

/** How the server is doing: address, players, mode and version, its key, and whether players can reach it. */
export function StatusCard({ server }: { server: Server }) {
  return (
    <Card>
      <CardHeader title="Status" description={server.online ? `Last heartbeat ${ago(server.heartbeat_at)}` : 'Start your server with its license key to bring it online.'} />
      <CardBody>
        <dl className="grid grid-cols-2 gap-5 sm:grid-cols-4">
          <Stat label={server.online && server.relayed ? 'Relay' : 'Address'}>{address(server)}</Stat>
          <Stat label="Players">{server.online ? `${server.players} / ${server.max_players}` : '—'}</Stat>
          <Stat label="Mode">{server.game_mode || '—'}</Stat>
          <Stat label="Version">{server.version || '—'}</Stat>
        </dl>
        {server.online && server.relayed && server.address !== null && (
          <p className="mt-5 text-secondary text-fg-2">
            Through your relay at <span className="font-mono">{`${server.address}:${server.port}`}</span>: players connect there, and your server's own
            address is not shown to anyone.
          </p>
        )}
        {server.key && (
          <div className="mt-5">
            <p className="text-caption text-fg-3">Server key</p>
            <p className="mt-1 font-mono text-secondary break-all text-fg-2">{server.key}</p>
            <p className="mt-1 text-caption text-fg-4">
              Players' games check that the server shows this key. Keep the server's <code className="font-mono">db</code> folder when you move or
              reinstall it, or it makes a new one.
            </p>
          </div>
        )}
        <Reachability server={server} />
      </CardBody>
    </Card>
  );
}
