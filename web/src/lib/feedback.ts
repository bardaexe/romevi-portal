// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { sentence } from '@romevi/social/errors';
import { toast } from 'sonner';
import { ApiError } from './api';

export { sentence };

/** A failed request as a toast: the API's message as it is, or `fallback`. */
export function toastError(error: unknown, fallback: string) {
  toast.error(error instanceof ApiError ? error.message : fallback);
}
