// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { FriendsButton as SharedButton, FriendsRail as SharedRail } from '@romevi/social';
import { useLocation } from 'react-router';

/** The width at which the friends list sits down the right edge (Tailwind `xl`). */
const RAIL = '(min-width: 1280px)';

/** Wide screens: the friends list down the right edge, the sidebar's mirror. */
export function FriendsRail() {
  return <SharedRail media={RAIL} className="fixed top-16 right-0 bottom-0 hidden w-[clamp(248px,20vw,288px)] xl:flex" />;
}

/** Narrower screens: a button that opens the friends list from the right, with a dot for requests. */
export function FriendsButton({ className, touch }: { className?: string; touch?: boolean }) {
  const { pathname } = useLocation();
  return <SharedButton className={className} touch={touch} railMedia={RAIL} page={pathname} />;
}
