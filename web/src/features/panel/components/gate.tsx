// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { CloudOff, Hourglass, Lock, PowerOff, Puzzle } from 'lucide-react';
import type { ReactNode } from 'react';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { barrier, usePanel, type Barrier } from '../context';
import type { Right } from '../types';

const DOCS = 'https://docs.romevi.net/owners/panel';

const WHY: Record<Barrier, { icon: typeof Lock; title: string; text: ReactNode }> = {
  right: { icon: Lock, title: 'Not yours to open', text: 'The server’s owner has not given you this right.' },
  away: {
    icon: CloudOff,
    title: 'Not connected',
    text: (
      <>
        The server connects here by itself when it starts with its license key. <a className="text-accent-fg hover:underline" href={DOCS}>What to check</a>
      </>
    ),
  },
  old: { icon: Hourglass, title: 'Another version', text: 'This server’s build and the portal do not understand each other yet. Update the server.' },
  forbidden: { icon: Lock, title: 'Switched off on the server', text: 'Its server.toml does not let the portal do this ([portal_control]).' },
  down: { icon: PowerOff, title: 'The server is down', text: 'This works while it runs. Start it on the overview.' },
};

/** `children` when the one who looks may use them now, else why not. */
export function Gate({ right, running = false, children }: { right: Right; running?: boolean; children: ReactNode }) {
  const why = barrier(usePanel(), right, running);
  if (!why) return children;
  const { icon, title, text } = WHY[why];
  return (
    <Card>
      <Empty icon={icon} title={title}>
        {text}
      </Empty>
    </Card>
  );
}

/** A part this server's build does not have. */
export function NotInThisBuild({ what }: { what: string }) {
  return (
    <Card>
      <Empty icon={Puzzle} title="Not in this build">
        {what} come with a newer server build. The server updates itself at its next start.
      </Empty>
    </Card>
  );
}

/** An answer that failed, in the server's words. */
export function Failed({ error }: { error: Error }) {
  return (
    <p role="alert" className="rounded-lg border border-bad/20 bg-bad/8 px-4 py-3 text-body text-bad">
      {error.message}
    </p>
  );
}
