// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Flag } from 'lucide-react';
import { useState } from 'react';
import { Link } from 'react-router';
import { toast } from 'sonner';
import { reasonLabel } from '@/components/report-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Empty } from '@/components/ui/empty';
import { SkeletonRows } from '@/components/ui/skeleton';
import { PageHeader } from '@/layouts/app-shell';
import { RequireRole } from '@/layouts/guards';
import { api } from '@/lib/api';
import { cn } from '@/lib/cn';
import { ago, dateTime } from '@/lib/format';
import { useStaffReports } from '@/lib/queries';
import type { StaffReport } from '@/lib/types';
import { useTitle } from '@/lib/use-title';

export function StaffReportsPage() {
  return (
    <RequireRole role="support">
      <Inner />
    </RequireRole>
  );
}

function Inner() {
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
            className={cn('pressable h-8 cursor-pointer rounded-md px-3 text-secondary pointer-coarse:h-10', closed === value ? 'bg-fill-4 font-medium text-fg' : 'text-fg-3 hover:text-fg')}
          >
            {label}
          </button>
        ))}
      </div>
      {reports.isPending ? (
        <SkeletonRows />
      ) : reports.data?.length ? (
        <Card className="divide-y divide-line overflow-hidden">
          {reports.data.map((r) => (
            <ReportRow key={r.id} report={r} />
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
    mutationFn: () => api.post(`/reports/${report.id}/close`),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['staff-reports'] });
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
