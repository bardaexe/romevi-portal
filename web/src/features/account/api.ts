// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api, upload } from '@/lib/api';
import type { Privacy, User } from '@/features/session';

// Your account and profile: what people see of you, where you are signed in, and what the
// game servers you played on may have of your profile.

export interface SessionInfo {
  id: string;
  created_at: string;
  last_seen_at: string;
  ip: string | null;
  user_agent: string | null;
  current: boolean;
}

/** A launcher signed in to the account. */
export interface LauncherSignIn {
  id: string;
  device: string | null;
  created_at: string;
  last_seen_at: string;
}

/** A benchmark session the account shared from the launcher. */
export interface BenchSession {
  id: string;
  channel: string;
  build: string;
  version: string | null;
  gpu: string | null;
  seconds: number | null;
  created_at: string;
}

/** A profile field a game server gets only when you share it. Picture, username and nickname go to every server you join. */
export type ProfileField = 'email' | 'about';

/** Your decision for one field on one server: `never` is "Don't ask again". */
export type ShareDecision = 'shared' | 'refused' | 'never';

/** A server you decided something for, and each field's decision (a field left out is undecided). */
export interface ProfileShares {
  server_id: string;
  /** The server's name as the portal lists it. */
  name: string;
  fields: Partial<Record<ProfileField, ShareDecision>>;
  updated_at: string;
}

export const accountKeys = {
  sessions: ['sessions'] as const,
  launchers: ['launchers'] as const,
  bench: ['bench-mine'] as const,
  profileShares: ['profile-shares'] as const,
};

export function useSessions() {
  return useQuery({ queryKey: accountKeys.sessions, queryFn: ({ signal }) => api.get<SessionInfo[]>('/account/sessions', signal) });
}

export function useLaunchers() {
  return useQuery({ queryKey: accountKeys.launchers, queryFn: ({ signal }) => api.get<LauncherSignIn[]>('/account/launchers', signal) });
}

export function useBenchSessions() {
  return useQuery({ queryKey: accountKeys.bench, queryFn: ({ signal }) => api.get<BenchSession[]>('/bench/mine', signal) });
}

/** The servers you share profile fields with, or decided something for. */
export function useProfileShares() {
  return useQuery({ queryKey: accountKeys.profileShares, queryFn: ({ signal }) => api.get<ProfileShares[]>('/account/profile-shares', signal) });
}

// Profile.

export function uploadAvatar(file: File, onProgress: (fraction: number) => void) {
  return upload<User>('/account/avatar', file, onProgress);
}

export function removeAvatar() {
  return api.delete<User>('/account/avatar');
}

export function saveProfile(patch: { nickname?: string; about?: string }) {
  return api.patch<User>('/account/profile', patch);
}

export function savePrivacy(privacy: Privacy) {
  return api.put<User>('/account/privacy', privacy);
}

export function setProfileShare(serverId: string, field: ProfileField, decision: 'shared' | 'refused') {
  return api.put<ProfileShares>(`/account/profile-shares/${serverId}`, { field, decision });
}

/** Undoes "Don't ask again": the server may ask again the next time you play there. */
export function letAskAgain(serverId: string) {
  return api.post(`/account/profile-shares/${serverId}/ask-again`);
}

// Sign-in.

export function changeEmail(email: string, password: string | null) {
  return api.post<User>('/account/email', { email, password });
}

export function changePassword(current: string | null, next: string) {
  return api.post('/account/password', { current_password: current, new_password: next });
}

export function endSession(id: string) {
  return api.delete(`/account/sessions/${id}`);
}

export function endOtherSessions() {
  return api.delete('/account/sessions/others');
}

export function endLauncher(id: string) {
  return api.delete(`/account/launchers/${id}`);
}

export function removeBenchSessions() {
  return api.delete<{ removed: number }>('/bench/mine');
}

export function deleteAccount(confirm: string, password: string | null) {
  return api.delete('/account', { confirm, password });
}
