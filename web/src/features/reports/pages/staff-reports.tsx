// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { reasonLabel } from '@romevi/social';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Flag } from 'lucide-react';
import { useState } from 'react';
import { Link } from 'react-router';
import { toast } from 'sonner';
import { Badge } from '@/ui/badge';
import { Button } from '@/ui/button';
import { Card } from '@/ui/card';
import { Empty } from '@/ui/empty';
import { SkeletonRows } from '@/ui/skeleton';
import { PageHeader } from '@/shell/page-header';
import { classNames } from '@/lib/class-names';
import { ago, dateTime } from '@/lib/format';
import { useTitle } from '@/lib/use-title';
import { closeReport, reportKeys, useStaffReports, type StaffReport } from '../api';

/** Reported players and servers (the router lets only support staff in). */
export function StaffReportsPage() {
  useTitle('Reports');
  const [closed, setClosed] = useState(false);
  const reports = useStaffReports(closed);
  return (
    <>
      <PageHeader title="Reports" description="Players and servers reported by players, newest first. Reporters are shown only to staff." />
      <div className="mb-4 flex gap-1.5">
        {([
          [false, 'Open'],
          [true, 'Closed'],
        ] as const).map(([value, label]) => (
          <button
            key={label}
            onClick={() => setClosed(value)}
            className={classNames('pressable h-8 cursor-pointer rounded-md px-3 text-secondary pointer-coarse:h-10', closed === value ? 'bg-fill-4 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
          >
            {label}
          </button>
        ))}
      </div>
      {reports.isPending ? (
        <SkeletonRows />
      ) : reports.data?.length ? (
        <Card className="divide-y divide-line overflow-hidden">
          {reports.data.map((report) => (
            <ReportRow key={report.id} report={report} />
          ))}
        </Card>
      ) : (
        <Card>
          <Empty icon={Flag} title="Nothing here">
            {closed ? 'No closed reports.' : 'No open reports.'}
          </Empty>
        </Card>
      )}
    </>
  );
}

function ReportRow({ report }: { report: StaffReport }) {
  const queryClient = useQueryClient();
  const close = useMutation({
    mutationFn: () => closeReport(report.id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: reportKeys.staffReportsAll });
      toast.success('Report closed.');
    },
  });
  return (
    <div className="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-start">
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <Badge tone={report.kind === 'server' ? 'accent' : 'neutral'}>{report.kind}</Badge>
          {report.kind === 'server' ? (
            <Link to={`/browse/${report.target_id}`} className="truncate font-medium hover:text-accent-fg">
              {report.target_name}
            </Link>
          ) : (
            <span className="truncate font-medium">@{report.target_name}</span>
          )}
          <span className="text-secondary text-fg-3">· {reasonLabel(report.kind, report.reason)}</span>
        </div>
        {report.details && <p className="mt-1.5 max-w-[65ch] text-body whitespace-pre-line break-words text-fg-2">{report.details}</p>}
        <p className="mt-1.5 text-caption text-fg-4" title={dateTime(report.created_at)}>
          From @{report.reporter} · {ago(report.created_at)}
          {report.closed_at && ` · closed ${ago(report.closed_at)}`}
        </p>
      </div>
      {!report.closed_at && (
        <Button size="sm" loading={close.isPending} onClick={() => close.mutate()}>
          Close
        </Button>
      )}
    </div>
  );
}
