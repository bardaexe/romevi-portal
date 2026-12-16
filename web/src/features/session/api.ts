// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { api } from '@/lib/api';

/** Sends the email confirmation link again, to the address on the account. */
export function resendConfirmation() {
  return api.post('/auth/email/resend');
}
