// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

// Server mods: what the staff blocked on every server, and what people report.

/** Why a mod is blocked or reported; servers and players are told it. */
export const REASONS = [
  ['harmful', 'It harms PCs or accounts'],
  ['rights', 'It uses work without permission'],
  ['illegal', 'It is illegal'],
  ['other', 'Something else'],
] as const;

export type Reason = (typeof REASONS)[number][0];

export const reasonText = (reason: string) => REASONS.find(([code]) => code === reason)?.[1] ?? reason;

export interface Block {
  id: string;
  sha256: string | null;
  mod: string | null;
  name: string;
  why: string;
  reason: string;
  created_by: string | null;
  created_at: string;
  lifted_by: string | null;
  lifted_at: string | null;
  lift_reason: string | null;
}

/** By `sha256` or by `mod`. */
export interface NewBlock {
  sha256?: string;
  mod?: string;
  name: string;
  why: Reason;
  reason: string;
}

export interface ModReport {
  id: string;
  name: string;
  sha256: string | null;
  mod: string | null;
  server: string;
  reason: string;
  details: string;
  reporter: string;
  created_at: string;
  closed_at: string | null;
}

export interface NewModReport {
  name: string;
  sha256?: string;
  mod?: string;
  server: string;
  reason: Reason;
  details: string;
}

export const modKeys = {
  blocks: ['mod-blocks'] as const,
  reports: ['mod-reports'] as const,
};

export function useBlocks() {
  return useQuery({ queryKey: modKeys.blocks, queryFn: ({ signal }) => api.get<Block[]>('/mods/blocks', signal) });
}

export const blockMod = (entry: NewBlock) => api.post('/mods/blocks', entry);

export const liftBlock = (id: string, reason: string) => api.post(`/mods/blocks/${id}/lift`, { reason });

export function useModReports() {
  return useQuery({
    queryKey: modKeys.reports,
    queryFn: ({ signal }) => api.get<ModReport[]>('/mods/reports/staff', signal),
    placeholderData: keepPreviousData,
  });
}

export const closeModReport = (id: string) => api.post(`/mods/reports/${id}/close`);

export const reportMod = (report: NewModReport) => api.post('/mods/reports', report);
