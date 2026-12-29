// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

// Server mods: what the staff blocked on every server, and what people report.

/** What a report says is wrong. */
export const REASONS = [
  ['harmful', 'It harms PCs or accounts'],
  ['rights', 'It uses work without permission'],
  ['illegal', 'It is illegal'],
  ['other', 'Something else'],
] as const;

export type Reason = (typeof REASONS)[number][0];

export const reasonText = (reason: string) => REASONS.find(([code]) => code === reason)?.[1] ?? reason;

/** What an entry blocks, with what the form asks for. */
export const KINDS = [
  { kind: 'file', label: 'One file', value: 'SHA-256', hint: 'A package, or a file in one.' },
  { kind: 'page', label: 'A mod, every version', value: 'Address of its page', hint: 'On github.com, gitlab.com, codeberg.org, viper-mods.com or vicemods6.com. A mod ViperMods only links to: the page of its project.' },
  { kind: 'creator', label: 'A creator', value: 'Creator', hint: 'github:name, gitlab:name, codeberg:name, vipermods:name or vicemods:name.' },
  { kind: 'source', label: 'A whole source', value: 'Source', hint: 'github, gitlab, codeberg, vipermods or vicemods. Nothing new is downloaded from there; what players have keeps working.' },
] as const;

export type Kind = (typeof KINDS)[number]['kind'];

export interface Block {
  id: string;
  kind: Kind;
  value: string;
  name: string;
  why: string;
  reason: string;
  created_by: string | null;
  created_at: string;
  lifted_by: string | null;
  lifted_at: string | null;
  lift_reason: string | null;
}

export type NewBlock = Pick<Block, 'kind' | 'value' | 'name' | 'why' | 'reason'>;

/** How players sign in at Vice Mods: the client id it gave ROME VI, and its addresses. */
export interface SignIn {
  client_id: string;
  authorize_url: string;
  token_url: string;
}

export interface ModReport {
  id: string;
  name: string;
  sha256: string | null;
  page: string | null;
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
  page?: string;
  server: string;
  reason: Reason;
  details: string;
}

export const modKeys = {
  blocks: ['mod-blocks'] as const,
  reports: ['mod-reports'] as const,
  signIn: ['mod-sign-in'] as const,
  viceMods: ['mod-vicemods'] as const,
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

export function useSignIn(enabled: boolean) {
  return useQuery({ queryKey: modKeys.signIn, queryFn: ({ signal }) => api.get<SignIn | null>('/mods/sign-in', signal), enabled });
}

/** Whether Vice Mods is on as a source, for an admin. */
export function useViceMods(enabled: boolean) {
  return useQuery({ queryKey: modKeys.viceMods, queryFn: ({ signal }) => api.get<{ on: boolean }>('/mods/vicemods', signal), enabled });
}

export const switchViceMods = (on: boolean) => api.put('/mods/vicemods', { on });

export const setSignIn = (signIn: SignIn) => api.put('/mods/sign-in', signIn);

export const clearSignIn = () => api.delete('/mods/sign-in');
