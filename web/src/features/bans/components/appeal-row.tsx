// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Badge } from '@/ui/badge';
import { dateTime } from '@/lib/format';
import type { Appeal } from '../api';
import { OUTCOMES } from '../words';

/** An appeal the player sent: what they wrote, and the answer once a person gave it. */
export function AppealRow({ appeal }: { appeal: Appeal }) {
  return (
    <div className="px-5 py-4">
      <div className="flex flex-wrap items-center gap-2">
        <h3 className="font-medium text-fg">Appeal to case {appeal.ban_number}</h3>
        {appeal.round > 1 && <Badge>With new facts</Badge>}
        <Badge tone={appeal.decided_at ? 'neutral' : 'warn'}>{appeal.decided_at ? 'Answered' : 'Being read'}</Badge>
      </div>
      <p className="mt-0.5 text-secondary text-fg-3">Sent {dateTime(appeal.created_at)}</p>
      <p className="mt-2 text-body leading-relaxed break-words whitespace-pre-wrap text-fg-2">{appeal.body}</p>
      {appeal.decided_at && (
        <div className="mt-3 rounded-md border border-accent/25 bg-accent/[0.04] px-4 py-3">
          <p className="text-secondary text-fg-3">ROME VI, {dateTime(appeal.decided_at)}</p>
          {appeal.outcome && OUTCOMES[appeal.outcome] && <p className="mt-1 font-medium text-fg">{OUTCOMES[appeal.outcome]}</p>}
          {appeal.reply && <p className="mt-1 text-body leading-relaxed break-words whitespace-pre-wrap text-fg-2">{appeal.reply}</p>}
        </div>
      )}
    </div>
  );
}
