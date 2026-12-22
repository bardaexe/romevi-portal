// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { api } from '@/lib/api';

// Bans and appeals. They live in the anti-cheat service, which the API asks (docs/api.md,
// "Anti-cheat"); without that service every request here answers 503 guard_unavailable.

/** A ban in force, as the banned player may see it. */
export interface Ban {
  /** The case number, in the message that refuses them. */
  number: number;
  /** From every server, or from the servers of one owner. */
  kind: 'global' | 'server';
  server_id: string | null;
  reason: string;
  since: string;
  until: string | null;
}

export interface Appeal {
  id: string;
  number: number;
  ban_number: number;
  /** 1, or 2 for the second one, on new facts. */
  round: number;
  body: string;
  created_at: string;
  outcome: string | null;
  reply: string | null;
  decided_at: string | null;
}

export interface Standing {
  bans: Ban[];
  appeals: Appeal[];
}

/** One thing the service tells staff, shown as it comes: what it looks at is not named here. */
export type Fact = Record<string, unknown>;

export interface Case {
  id: string;
  number: number;
  account_id: string;
  code: number;
  /** What the code is called; null from a service that does not say. */
  label?: string | null;
  category: string;
  state: string;
  opened_at: string;
  hold_until: string | null;
  decided_at: string | null;
  /** One person gave both approvals, being the only one. */
  single_person: boolean;
  /** Set while its ban has to be looked at again. */
  review_since: string | null;
}

export interface CaseDetail {
  case: Case;
  evidence: Fact[];
  /** What is still missing before it can be approved. */
  missing: string[];
  /** `at` in seconds since 1970. */
  approvals: { staff: string; at: number }[];
}

export interface BanDetail {
  id: string;
  number: number;
  account: string | null;
  case: string | null;
  category: string;
  /** In seconds since 1970. */
  created_at: number;
  lifted: boolean;
  identifiers: (Fact & { id: string; link: string; removed_at: string | null })[];
}

export interface QueuedAppeal extends Appeal {
  ban_id: string;
  account_id: string;
  /** Who answered it. */
  decided_by?: string | null;
  /** Answered by someone who approved the ban, because nobody else could. */
  decided_alone?: boolean;
  /** What a reviewer would answer; it waits for an admin. */
  prepared?: PreparedAnswer | null;
}

export interface PreparedAnswer {
  id: string;
  outcome: Outcome;
  reply: string;
  /** The parts that would leave the ban, for `split`. */
  identifiers: string[];
  /** For the admin; the player never sees it. */
  reason: string;
  prepared_by: string;
  prepared_at: string;
}

/** Someone who may see cases: chosen by an admin, or an admin. */
export interface Reviewer {
  id: string;
  username: string;
  reviewer: boolean;
  admin: boolean;
}

export interface Wave {
  id: string;
  number: number;
  kind: string;
  state: string;
  created_at: string;
  run_at: string | null;
  started_by: string | null;
  confirmed_by: string | null;
  finished_at: string | null;
  size_limit: number;
  applied: number;
  listed: number;
}

export interface WaveDetail {
  wave: Wave;
  cases: { case_id: string; number: number; account_id: string; category: string; outcome: string; skip_reason: string | null }[];
}

export interface AuditEntry {
  id: string;
  at: string;
  staff_id: string | null;
  role: string | null;
  action: string;
  subject: string | null;
  detail: Fact;
}

export interface GuardStatus {
  configured: boolean;
  connected: boolean;
  service: { waves_stopped?: boolean } | null;
}

export type Outcome = 'upheld' | 'lifted' | 'split' | 'account_only';

/** The most ids of one kind the API looks up at once. */
const NAMES_MAX = 500;
/** How long a page of names stays: accounts are rarely renamed. */
const NAMES_STALE_MS = 300_000;

export const banKeys = {
  standing: ['standing'] as const,
  /** Everything staff see, so one decision refreshes all of it. */
  staff: ['guard'] as const,
  status: ['guard', 'status'] as const,
};

/** Your bans and appeals. A failure is an answer: there may be no anti-cheat service. */
export function useStanding() {
  return useQuery({ queryKey: banKeys.standing, queryFn: ({ signal }) => api.get<Standing>('/account/standing', signal), retry: false });
}

export function useFileAppeal() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (appeal: { ban: number; body: string; new_facts: boolean }) => api.post<Appeal>('/account/appeals', appeal),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: banKeys.standing }),
    onError: () => {},
  });
}

export function useGuardStatus(enabled = true) {
  return useQuery({ queryKey: banKeys.status, queryFn: ({ signal }) => api.get<GuardStatus>('/admin/guard/status', signal), enabled, retry: false });
}

/** Something staff read from the service, by its path there. */
export function useStaff<T>(path: string, enabled = true) {
  return useQuery({ queryKey: [...banKeys.staff, path], queryFn: ({ signal }) => api.get<T>(`/admin/guard${path}`, signal), enabled });
}

/** Something staff decide. Every decision is recorded by the service. */
export function useDecide<T = unknown>(onDone?: (answer: T) => void) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ path, body }: { path: string; body?: unknown }) => api.post<T>(`/admin/guard${path}`, body),
    onSuccess: (answer) => onDone?.(answer),
    // Also after a refusal: someone else may have decided meanwhile.
    onSettled: () => void queryClient.invalidateQueries({ queryKey: banKeys.staff }),
  });
}

/** Makes someone a reviewer, or no longer one. The portal records it. */
export function useSetReviewer() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, reviewer }: { id: string; reviewer: boolean }) => api.put(`/admin/guard/reviewers/${id}`, { reviewer }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: banKeys.staff }),
  });
}

/** Accounts to choose from, by a part of their name. */
export function useAccounts(query: string) {
  return useQuery({
    queryKey: ['accounts-to-choose', query],
    queryFn: ({ signal }) => api.get<{ id: string; username: string; nickname: string; disabled: boolean }[]>(`/admin/users?q=${encodeURIComponent(query)}`, signal),
    enabled: query !== '',
  });
}

export interface Names {
  accounts: Record<string, string>;
  servers: Record<string, string>;
}

/** The names behind the service's ids. Looked up on the portal; the service never learns them. */
export function useNames(accounts: (string | null)[], servers: (string | null)[] = []): Names {
  const wanted = (ids: (string | null)[]) => [...new Set(ids.filter((id) => id !== null))].sort().slice(0, NAMES_MAX);
  const ids = { accounts: wanted(accounts), servers: wanted(servers) };
  const names = useQuery({
    queryKey: ['guard-names', ids],
    queryFn: () => api.post<Names>('/admin/guard/names', ids),
    enabled: ids.accounts.length + ids.servers.length > 0,
    staleTime: NAMES_STALE_MS,
  });
  return names.data ?? { accounts: {}, servers: {} };
}
