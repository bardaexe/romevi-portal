// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { toast } from 'sonner';
import { Button } from '@/ui/button';
import { dateTime } from '@/lib/format';
import { useDecide, useStaff, type BanDetail, type Names, type PreparedAnswer as Prepared } from '../api';
import { ANSWERS } from '../words';
import { Facts } from './facts';
import { Person } from './person';

/**
 * What a reviewer prepared for an appeal. `admin`: they carry it out as it stands, or answer
 * otherwise; for a reviewer it only waits.
 */
export function PreparedAnswer({ appeal, banId, prepared, names, admin, onOther }: { appeal: string; banId: string; prepared: Prepared; names: Names; admin: boolean; onOther: () => void }) {
  const split = prepared.outcome === 'split';
  const ban = useStaff<BanDetail>(`/bans/${banId}`, split);
  const parts = ban.data?.identifiers.filter((part) => prepared.identifiers.includes(part.id));
  // Nobody confirms parts they can't see: those leave the ban for good.
  const seen = !split || parts?.length === prepared.identifiers.length;
  const confirm = useDecide(() => toast.success('Done. The player can read the answer now.'));
  return (
    <div className="space-y-3 rounded-md border border-line bg-fill-1 px-4 py-3">
      <p className="text-secondary text-fg-3">
        Prepared by <Person id={prepared.prepared_by} names={names} />, {dateTime(prepared.prepared_at)}
        {!admin && '. An admin confirms it.'}
      </p>
      <p className="font-medium text-fg">{ANSWERS.find((answer) => answer.outcome === prepared.outcome)?.label ?? prepared.outcome}</p>
      {split && (parts ? <Facts rows={parts} /> : <p className="text-body text-fg-3">{ban.isError ? 'The chosen parts could not be loaded.' : 'Loading the chosen parts…'}</p>)}
      <Said title="Why">{prepared.reason}</Said>
      <Said title="What the player reads">{prepared.reply}</Said>
      <div className="flex flex-wrap gap-2">
        {admin && (
          <Button variant="primary" disabled={!seen} loading={confirm.isPending} onClick={() => confirm.mutate({ path: `/appeals/${appeal}/confirm`, body: { prepared: prepared.id } })}>
            Confirm
          </Button>
        )}
        <Button variant="ghost" disabled={confirm.isPending} onClick={onOther}>
          Answer otherwise
        </Button>
      </div>
    </div>
  );
}

function Said({ title, children }: { title: string; children: string }) {
  return (
    <div>
      <p className="text-caption text-fg-3">{title}</p>
      <p className="text-body leading-relaxed break-words whitespace-pre-wrap text-fg-2">{children}</p>
    </div>
  );
}
