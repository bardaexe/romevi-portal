// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import type { ReportKind } from '@romevi/social';
import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

// The staff's list of reported players and servers. Sending one is the shared package's.

export interface StaffReport {
  id: string;
  reason: string;
  details: string;
  reporter: string;
  kind: ReportKind;
  target_id: string;
  target_name: string;
  created_at: string;
  closed_at: string | null;
}

export const reportKeys = {
  /** Both lists, open and closed. */
  staffReportsAll: ['staff-reports'] as const,
  staffReports: (closed: boolean) => ['staff-reports', closed] as const,
};

export function useStaffReports(closed: boolean) {
  return useQuery({
    queryKey: reportKeys.staffReports(closed),
    queryFn: ({ signal }) => api.get<StaffReport[]>(`/reports/staff${closed ? '?closed=true' : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}

export function closeReport(id: string) {
  return api.post(`/reports/${id}/close`);
}
