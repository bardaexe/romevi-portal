// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useQuery } from '@tanstack/react-query';
import { api } from '@/lib/api';

/** How long a fetched profile counts as fresh. */
const PROFILE_STALE_MS = 30_000;

// Someone's profile, as you may see it.

export interface ProfileServer {
  id: string;
  name: string;
  description: string;
  region: string;
  online: boolean;
  players: number | null;
  max_players: number | null;
  icon_url: string | null;
}

export interface ProfileAsset {
  id: string;
  name: string;
  description: string;
  updated_at: string;
}

export interface Relation {
  me: boolean;
  friend: 'none' | 'friends' | 'outgoing' | 'incoming';
  /** You blocked them. */
  blocked: boolean;
  can_request: boolean;
  can_message: boolean;
}

/** Someone's profile as you may see it: a null part is hidden from you. */
export interface Profile {
  id: string;
  username: string;
  nickname: string;
  avatar_url: string | null;
  joined: string;
  staff: boolean;
  about: string | null;
  servers: ProfileServer[] | null;
  assets: ProfileAsset[] | null;
  /** Null when signed out. */
  relation: Relation | null;
}

export const profileKeys = {
  /** Every profile: what you changed shows on all of them. */
  all: ['profile'] as const,
  profile: (key: string) => ['profile', key] as const,
};

/** Someone's profile, by id or username. */
export function useProfile(key: string | undefined, enabled = true) {
  return useQuery({
    queryKey: profileKeys.profile(key ?? ''),
    queryFn: ({ signal }) => api.get<Profile>(`/users/${encodeURIComponent(key!)}`, signal),
    enabled: !!key && enabled,
    staleTime: PROFILE_STALE_MS,
  });
}
