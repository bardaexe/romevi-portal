// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { ago } from '@/lib/format';
import { closeModReport, modKeys, reasonText, type ModReport } from '../api';

/** The open reports; "Block" fills the form with what the report names. */
export function ReportList({ reports, onBlock }: { reports: ModReport[]; onBlock: (report: ModReport) => void }) {
  const queryClient = useQueryClient();
  const close = useMutation({
    mutationFn: (id: string) => closeModReport(id),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: modKeys.reports }),
  });
  return (
    <Card className="divide-y divide-line overflow-hidden">
      {reports.map((report) => (
        <div key={report.id} className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-start">
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="truncate font-medium">{report.name}</span>
              <span className="text-secondary text-fg-3">· {reasonText(report.reason)}</span>
            </div>
            {report.page && <p className="mt-1 text-caption break-all text-fg-3">{report.page}</p>}
            {report.sha256 && <p className="mt-1 text-caption break-all text-fg-3">{report.sha256}</p>}
            {report.details && <p className="mt-1.5 max-w-[65ch] text-body whitespace-pre-line break-words text-fg-2">{report.details}</p>}
            <p className="mt-1.5 text-caption break-words text-fg-4">
              From @{report.reporter} · {ago(report.created_at)}
              {report.server && ` · on ${report.server}`}
            </p>
          </div>
          <div className="flex gap-2">
            <Button size="sm" onClick={() => onBlock(report)}>
              Block
            </Button>
            <Button size="sm" variant="ghost" disabled={close.isPending} onClick={() => close.mutate(report.id)}>
              Close
            </Button>
          </div>
        </div>
      ))}
      {!reports.length && <p className="px-5 py-4 text-secondary text-fg-3">No open reports.</p>}
    </Card>
  );
}
