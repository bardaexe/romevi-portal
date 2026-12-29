// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How long the signed-in account counts as fresh. */
const ME_STALE_MS = 60_000;

// Who is signed in: the account as the API sends it, signing in, signing up and the links
// sent by email.

export type Role = 'developer' | 'support' | 'admin';

export type Audience = 'everyone' | 'friends' | 'nobody';

/** Who sees what on someone's profile, and who may reach them. */
export interface Privacy {
  show_about: Audience;
  show_servers: Audience;
  show_assets: Audience;
  friend_requests: 'everyone' | 'nobody';
  messages: 'friends' | 'nobody';
}

export interface User {
  id: string;
  username: string;
  email: string | null;
  email_verified_at: string | null;
  nickname: string;
  roles: Role[];
  has_password: boolean;
  created_at: string;
  /** The profile picture, or null for none. */
  avatar_url: string | null;
  /** A few lines about themselves, on their profile. */
  about: string;
  privacy: Privacy;
  /** Reviews anti-cheat cases (an admin chose them for it). */
  guard_reviewer: boolean;
}

export const sessionKeys = {
  me: ['me'] as const,
};

export function useMe() {
  return useQuery({
    queryKey: sessionKeys.me,
    queryFn: ({ signal }) => api.get<{ user: User | null }>('/auth/me', signal).then((body) => body.user),
    staleTime: ME_STALE_MS,
  });
}

/** Hosted assets are for ROME VI developers for now (the developer role; admins hold every role). */
export function usesAssets(user: User | null | undefined) {
  return hasRole(user, 'developer');
}

export function hasRole(user: User | null | undefined, role: Role) {
  return !!user && (user.roles.includes(role) || user.roles.includes('admin'));
}

/** Whether they see bans to decide: a reviewer prepares, only an admin approves. */
export function reviewsBans(user: User | null | undefined) {
  return !!user && (user.guard_reviewer || hasRole(user, 'admin'));
}

export function signIn(login: string, password: string) {
  return api.post<{ user: User }>('/auth/login', { login, password });
}

export interface Registration {
  username: string;
  email: string;
  nickname: string;
  password: string;
  adult: boolean;
}

export function register(registration: Registration) {
  return api.post<{ user: User }>('/auth/register', registration);
}

/** Confirms this session with the password, for 15 minutes: dangerous actions need it. */
export function confirmSession(password: string) {
  return api.post('/account/confirm', { password });
}

export function signOut() {
  return api.post('/auth/logout');
}

/** Whether a username or email is free: `{ username: true }` or `{ email: false }`. */
export function availability(kind: 'username' | 'email', value: string, signal?: AbortSignal) {
  return api.get<Record<string, boolean>>(`/auth/availability?${kind}=${encodeURIComponent(value)}`, signal);
}

export function forgotPassword(email: string) {
  return api.post('/auth/password/forgot', { email });
}

export function resetPassword(token: string | null, password: string) {
  return api.post('/auth/password/reset', { token, password });
}

export function verifyEmail(token: string | null) {
  return api.post('/auth/email/verify', { token });
}

/** Sends the email confirmation link again, to the address on the account. */
export function resendConfirmation() {
  return api.post('/auth/email/resend');
}

/** What the API says about an authorization request (the API's oauth `Checked`). */
export type AuthorizeRequest =
  | { status: 'ask'; client_id: string; client_name: string; scope: string[] }
  | { status: 'refused'; error: string; message: string }
  | { status: 'redirect'; redirect: string };

export function checkAuthorize(query: string, signal?: AbortSignal) {
  return api.get<AuthorizeRequest>(`/oauth/authorize?${query}`, signal);
}

/** The person's answer: the API says where the browser goes next. */
export function answerAuthorize(params: Record<string, string>, approve: boolean) {
  return api.post<{ redirect: string }>('/oauth/authorize', { ...params, approve });
}
