// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

/**
 * Where an OAuth authorization request (`/oauth/authorize?…`) waits while the person signs in or
 * makes an account on the way; the app shell sends them back to it afterwards.
 */
export const PENDING_AUTHORIZE = 'romevi.oauth-authorize';
