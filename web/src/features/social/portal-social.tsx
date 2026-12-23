// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { SocialProvider, type Place, type SocialHost } from '@romevi/social';
import { useMemo, type ReactNode } from 'react';
import { createPath, useLocation, useNavigate } from 'react-router';
import { hasRole, type User } from '@/features/session';
import { socialApi } from './api';
import { streamClient } from './stream-client';

/** A place's page on the portal. */
function address(place: Place): string {
  switch (place.kind) {
    case 'profile':
      return `/u/${encodeURIComponent(place.user)}`;
    case 'server':
      return `/browse/${place.id}`;
    case 'ticket':
      return `/support/${place.id}`;
    case 'tickets':
      return place.queue ? '/staff/tickets' : '/support';
  }
}

/** The portal as a host of friends, messages and support: its session, its pages as real links. */
export function PortalSocial({ user, children }: { user: User | null; children: ReactNode }) {
  const navigate = useNavigate();
  const here = createPath(useLocation());
  const id = user?.id;
  const username = user?.username;
  const staff = hasRole(user, 'support');
  const host = useMemo<SocialHost>(
    () => ({
      me: id && username ? { id, username, staff } : null,
      api: socialApi,
      chatClient: streamClient,
      address,
      // As a link does: the page you are on is not put in the history twice.
      open: (place) => void navigate(address(place), { replace: address(place) === here }),
    }),
    [id, username, staff, navigate, here],
  );
  return <SocialProvider host={host}>{children}</SocialProvider>;
}
