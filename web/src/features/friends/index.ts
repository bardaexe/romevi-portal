// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { lazy } from 'react';

// Friends: what other parts of the portal may use.
export { acceptFriend, block, friendKeys, removeFriend, requestFriend, unblock, useFriends, useIncomingCount } from './api';
export type { Friend, Friends, Person } from './api';

/** Loads the friends list and messages: the first time they are shown, or earlier when the page is idle. */
export const loadFriendsPanel = () => import('./components/friends-panel');

/** The friends list, with messages in its place when a conversation is open. Its code loads on first use. */
export const FriendsPanel = lazy(() => loadFriendsPanel().then((routeModule) => ({ default: routeModule.FriendsPanel })));
