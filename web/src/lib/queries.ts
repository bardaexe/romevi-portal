// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { api } from './api';
import type {
  AdminUser,
  Asset,
  AssetDetail,
  Friends,
  ListingPage,
  ServerPage,
  StaffReport,
  Plan,
  Profile,
  ProfileShares,
  Release,
  Server,
  SessionInfo,
  LauncherSignIn,
  BenchSession,
  Subscription,
  Ticket,
  TicketDetail,
  User,
} from './types';

export const keys = {
  me: ['me'] as const,
  servers: ['servers'] as const,
  server: (id: string) => ['servers', id] as const,
  assets: ['assets'] as const,
  asset: (id: string) => ['assets', id] as const,
  subscription: ['subscription'] as const,
  plans: ['plans'] as const,
  downloads: ['downloads'] as const,
  tickets: ['tickets'] as const,
  ticket: (id: string) => ['tickets', id] as const,
  staffTickets: (status: string) => ['staff-tickets', status] as const,
  sessions: ['sessions'] as const,
  launchers: ['launchers'] as const,
  bench: ['bench-mine'] as const,
  profileShares: ['profile-shares'] as const,
  adminUsers: (q: string) => ['admin-users', q] as const,
  publicServers: ['public-servers'] as const,
  publicStats: ['public-stats'] as const,
  serverPage: (id: string) => ['server-page', id] as const,
  friends: ['friends'] as const,
  staffReports: (closed: boolean) => ['staff-reports', closed] as const,
  profile: (key: string) => ['profile', key] as const,
  conversation: (id: string) => ['conversation', id] as const,
};

/** Someone's profile, by id or username. */
export function useProfile(key: string | undefined, enabled = true) {
  return useQuery({
    queryKey: keys.profile(key ?? ''),
    queryFn: ({ signal }) => api.get<Profile>(`/users/${encodeURIComponent(key!)}`, signal),
    enabled: !!key && enabled,
    staleTime: 30_000,
  });
}

export function useMe() {
  return useQuery({
    queryKey: keys.me,
    queryFn: ({ signal }) => api.get<{ user: User | null }>('/auth/me', signal).then((r) => r.user),
    staleTime: 60_000,
  });
}

export function useServers() {
  return useQuery({
    queryKey: keys.servers,
    queryFn: ({ signal }) => api.get<Server[]>('/servers', signal),
    // Status comes from heartbeats: keep it fresh while the page is open.
    refetchInterval: 20_000,
  });
}

export function useServer(id: string) {
  return useQuery({
    queryKey: keys.server(id),
    queryFn: ({ signal }) => api.get<Server>(`/servers/${id}`, signal),
    refetchInterval: 15_000,
  });
}

export function useAssets() {
  return useQuery({ queryKey: keys.assets, queryFn: ({ signal }) => api.get<Asset[]>('/assets', signal) });
}

export function useAsset(id: string) {
  return useQuery({ queryKey: keys.asset(id), queryFn: ({ signal }) => api.get<AssetDetail>(`/assets/${id}`, signal) });
}

export function useSubscription() {
  return useQuery({ queryKey: keys.subscription, queryFn: ({ signal }) => api.get<Subscription>('/subscription', signal) });
}

export function usePlans() {
  return useQuery({ queryKey: keys.plans, queryFn: ({ signal }) => api.get<Plan[]>('/plans', signal), staleTime: 300_000 });
}

export function useDownloads() {
  return useQuery({ queryKey: keys.downloads, queryFn: ({ signal }) => api.get<Release[]>('/downloads', signal), staleTime: 120_000 });
}

export function useTickets() {
  return useQuery({ queryKey: keys.tickets, queryFn: ({ signal }) => api.get<Ticket[]>('/support/tickets', signal) });
}

export function useTicket(id: string) {
  return useQuery({
    queryKey: keys.ticket(id),
    queryFn: ({ signal }) => api.get<TicketDetail>(`/support/tickets/${id}`, signal),
    refetchInterval: 30_000,
  });
}

export function useStaffTickets(status: string) {
  return useQuery({
    queryKey: keys.staffTickets(status),
    queryFn: ({ signal }) => api.get<Ticket[]>(`/support/staff/tickets${status ? `?status=${status}` : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}

export function useSessions() {
  return useQuery({ queryKey: keys.sessions, queryFn: ({ signal }) => api.get<SessionInfo[]>('/account/sessions', signal) });
}

export function useLaunchers() {
  return useQuery({ queryKey: keys.launchers, queryFn: ({ signal }) => api.get<LauncherSignIn[]>('/launcher/signins', signal) });
}

export function useBenchSessions() {
  return useQuery({ queryKey: keys.bench, queryFn: ({ signal }) => api.get<BenchSession[]>('/bench/mine', signal) });
}

/** The servers you share profile fields with, or decided something for. */
export function useProfileShares() {
  return useQuery({ queryKey: keys.profileShares, queryFn: ({ signal }) => api.get<ProfileShares[]>('/account/profile-shares', signal) });
}

export function useAdminUsers(q: string) {
  return useQuery({
    queryKey: keys.adminUsers(q),
    queryFn: ({ signal }) => api.get<AdminUser[]>(`/admin/users${q ? `?q=${encodeURIComponent(q)}` : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}

export function usePublicServers() {
  return useQuery({
    queryKey: keys.publicServers,
    queryFn: ({ signal }) => api.get<ListingPage>('/public/servers?limit=500', signal),
    refetchInterval: 15_000,
  });
}

export function usePublicStats() {
  return useQuery({
    queryKey: keys.publicStats,
    queryFn: ({ signal }) => api.get<{ servers: number; players: number }>('/public/stats', signal),
    refetchInterval: 15_000,
  });
}

export function useServerPage(id: string) {
  return useQuery({
    queryKey: keys.serverPage(id),
    queryFn: ({ signal }) => api.get<ServerPage>(`/public/servers/${id}/page`, signal),
    refetchInterval: 15_000,
  });
}

/** Friends and requests. Refreshed every 30 s while the tab is in view, for who plays where. */
export function useFriends() {
  return useQuery({
    queryKey: keys.friends,
    queryFn: ({ signal }) => api.get<Friends>('/friends', signal),
    refetchInterval: 30_000,
  });
}

export function useStaffReports(closed: boolean) {
  return useQuery({
    queryKey: keys.staffReports(closed),
    queryFn: ({ signal }) => api.get<StaffReport[]>(`/reports/staff${closed ? '?closed=true' : ''}`, signal),
    placeholderData: keepPreviousData,
  });
}

export function hasRole(user: User | null | undefined, role: 'developer' | 'support' | 'admin') {
  return !!user && (user.roles.includes(role) || user.roles.includes('admin'));
}
