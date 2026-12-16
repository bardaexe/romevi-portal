// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { toast } from 'sonner';
import { ApiError } from './api';

/** The API's messages are lowercase phrases; shown on their own, they read as sentences. */
export function sentence(message: string) {
  const text = message.charAt(0).toUpperCase() + message.slice(1);
  return /[.!?]$/.test(text) ? text : `${text}.`;
}

/** A failed request as a toast: the API's message as a sentence, or a general one. */
export function toastFailure(error: unknown) {
  toast.error(error instanceof ApiError ? sentence(error.message) : 'That did not work. Try again.');
}

/** A failed request as a toast: the API's message as it is, or `fallback`. */
export function toastError(error: unknown, fallback: string) {
  toast.error(error instanceof ApiError ? error.message : fallback);
}
