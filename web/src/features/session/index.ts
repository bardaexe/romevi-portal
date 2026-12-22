// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Who is signed in, and signing in and out: what other parts of the portal may use.
export { hasRole, usesAssets, resendConfirmation, sessionKeys, signOut, useMe } from './api';
export type { Audience, Privacy, Role, User } from './api';
export { PENDING_AUTHORIZE } from './oauth';
export { TermsPrompt } from './components/terms-prompt';
