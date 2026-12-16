// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

// Reports: players and servers reported to staff, and the staff's list of them.

export type ReportKind = 'player' | 'server';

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

export function sendReport(kind: ReportKind, target: string, reason: string, details: string) {
  return api.post('/reports', { kind, target, reason, details });
}

export function closeReport(id: string) {
  return api.post(`/reports/${id}/close`);
}
