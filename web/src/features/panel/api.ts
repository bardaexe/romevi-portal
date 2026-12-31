// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useInfiniteQuery, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { toast } from 'sonner';
import { api, request } from '@/lib/api';
import { toastError } from '@/lib/feedback';
import { isGivenUp, withConfirmation } from './confirmation';
import type { Bucket, Kind, Logged, Overview, Person, Right, Shared, Whitelist } from './types';

/** How often the server's state refreshes while its panel is shown. */
const OVERVIEW_REFRESH_MS = 5_000;
/** How often the servers shared with you refresh while shown. */
const SHARED_REFRESH_MS = 20_000;
/** A page of the log: the API sends this many lines at a time. */
const LOG_PAGE = 50;

const keys = {
  shared: ['servers', 'shared'] as const,
  overview: (id: string) => ['panel', id, 'overview'] as const,
  answer: (id: string, kind: Kind, args: object) => ['panel', id, 'answer', kind, args] as const,
  /** Every answer to orders of `kind`, whatever they were given. */
  answers: (id: string, kind: Kind) => ['panel', id, 'answer', kind] as const,
  people: (id: string) => ['panel', id, 'people'] as const,
  whitelist: (id: string) => ['panel', id, 'whitelist'] as const,
  log: (id: string) => ['panel', id, 'log'] as const,
  figures: (id: string, days: number) => ['panel', id, 'figures', days] as const,
};

/** Servers other people let you help with. */
export function useSharedServers() {
  return useQuery({
    queryKey: keys.shared,
    queryFn: ({ signal }) => api.get<Shared[]>('/servers/shared', signal),
    refetchInterval: SHARED_REFRESH_MS,
  });
}

export function useOverview(id: string) {
  return useQuery({
    queryKey: keys.overview(id),
    queryFn: ({ signal }) => api.get<Overview>(`/servers/${id}/panel`, signal),
    enabled: id !== '',
    refetchInterval: OVERVIEW_REFRESH_MS,
  });
}

/** Says why an action failed, unless whoever began it gave it up. */
function onError(error: Error) {
  if (!isGivenUp(error)) toastError(error, 'That did not work.');
}

/** Gives the server an order; what it answers. Its refusal is an `ApiError` with its own words. A dangerous one may ask for the password first. */
export async function order<T>(id: string, kind: Kind, args: object = {}, signal?: AbortSignal): Promise<T> {
  const answer = await withConfirmation(() => request<{ result: T }>('POST', `/servers/${id}/panel/orders`, { kind, args }, signal));
  return answer.result;
}

interface Asking {
  /** Milliseconds after which it is asked again. */
  every?: number;
  enabled?: boolean;
  /** Asked once for each time it is shown, never behind its reader's back: for what is being edited. */
  once?: boolean;
}

/** An order that only reads. */
export function useAnswer<T>(id: string, kind: Kind, args: object = {}, { every, enabled = true, once }: Asking = {}) {
  return useQuery({
    queryKey: keys.answer(id, kind, args),
    queryFn: ({ signal }) => order<T>(id, kind, args, signal),
    refetchInterval: every,
    enabled,
    ...(once && { staleTime: Infinity, gcTime: 0 }),
    // A server that is away or says no is not asked over and over.
    retry: false,
    placeholderData: keepPreviousData,
  });
}

/** An order that does something: says `done` when it is, and reads the answers of `changes` again. */
export function useOrder<T = unknown>(id: string, kind: Kind, { done, changes = [] }: { done?: string; changes?: Kind[] } = {}) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (args: object) => order<T>(id, kind, args),
    onError,
    onSuccess: () => {
      if (done) toast.success(done);
      for (const changed of changes) queryClient.invalidateQueries({ queryKey: keys.answers(id, changed) });
      queryClient.invalidateQueries({ queryKey: keys.overview(id) });
      queryClient.invalidateQueries({ queryKey: keys.log(id) });
    },
  });
}

export function usePeople(id: string) {
  return useQuery({ queryKey: keys.people(id), queryFn: ({ signal }) => api.get<Person[]>(`/servers/${id}/panel/people`, signal) });
}

/** Adds someone, or changes what they may do. */
export function useSavePerson(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ person, username, rights }: { person?: string; username: string; rights: Right[] }) =>
      withConfirmation(() =>
        person ? api.put<Person[]>(`/servers/${id}/panel/people/${person}`, { rights }) : api.post<Person[]>(`/servers/${id}/panel/people`, { username, rights }),
      ),
    onError,
    onSuccess: (people) => {
      queryClient.setQueryData(keys.people(id), people);
      queryClient.invalidateQueries({ queryKey: keys.log(id) });
    },
  });
}

/** Takes someone's rights away, or gives up your own. */
export function useRemovePerson(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (person: string) => withConfirmation(() => api.delete(`/servers/${id}/panel/people/${person}`)),
    onError,
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: keys.people(id) });
      queryClient.invalidateQueries({ queryKey: keys.shared });
    },
  });
}

/** The players of the whitelist whose name or note has `q`, from the one numbered `offset` on. */
export function useWhitelist(id: string, q: string, offset: number) {
  return useQuery({
    queryKey: [...keys.whitelist(id), q, offset],
    queryFn: ({ signal }) => api.get<Whitelist>(`/servers/${id}/whitelist?${new URLSearchParams({ q, offset: String(offset) })}`, signal),
    refetchInterval: OVERVIEW_REFRESH_MS,
    placeholderData: keepPreviousData,
  });
}

/** One change of the whitelist, which is read again after it. */
function useWhitelistChange<Args, Answer = unknown>(id: string, change: (args: Args) => Promise<Answer>) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: change,
    onError,
    // Also when it failed: part of it may be done.
    onSettled: () => {
      queryClient.invalidateQueries({ queryKey: keys.log(id) });
      return queryClient.invalidateQueries({ queryKey: keys.whitelist(id) });
    },
  });
}

export interface AboutPlayer {
  note: string;
  ends_at: string | null;
}

export const useSetWhitelist = (id: string) => useWhitelistChange(id, (set: { enabled?: boolean; message?: string }) => api.put(`/servers/${id}/whitelist`, set));

export const useAddToWhitelist = (id: string) =>
  useWhitelistChange(id, (add: AboutPlayer & { names: string[] }) => api.post<{ added: number; already: number; unknown: string[] }>(`/servers/${id}/whitelist/players`, add));

export const useChangeWhitelisted = (id: string) =>
  useWhitelistChange(id, ({ player, ...about }: AboutPlayer & { player: string }) => api.put(`/servers/${id}/whitelist/players/${player}`, about));

export const useRemoveFromWhitelist = (id: string) =>
  useWhitelistChange(id, ({ player, kick }: { player: string; kick: boolean }) => api.delete<{ kicked: boolean }>(`/servers/${id}/whitelist/players/${player}?kick=${kick}`));

export function useLog(id: string) {
  return useInfiniteQuery({
    queryKey: keys.log(id),
    queryFn: ({ pageParam, signal }) => api.get<Logged[]>(`/servers/${id}/panel/log${pageParam ? `?before=${pageParam}` : ''}`, signal),
    initialPageParam: '',
    getNextPageParam: (last) => (last.length < LOG_PAGE ? undefined : last.at(-1)?.id),
  });
}

export function useFigures(id: string, days: number) {
  return useQuery({
    queryKey: keys.figures(id, days),
    queryFn: ({ signal }) => api.get<Bucket[]>(`/servers/${id}/panel/figures?days=${days}`, signal),
    placeholderData: keepPreviousData,
  });
}

export function useForgetFigures(id: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: () => api.delete(`/servers/${id}/panel/figures`),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['panel', id, 'figures'] });
      toast.success('The statistics were deleted.');
    },
  });
}
