// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { toast } from 'sonner';
import type { Text } from './text';

/** A refused or failed request, as every host throws it: the API's status, code and message. */
export interface RequestFailure extends Error {
  /** The HTTP status, or 0 when the portal could not be reached. */
  readonly status: number;
  readonly code: string;
}

/** Told by its fields, not its class: each host has an error class of its own. */
export function isRequestFailure(error: unknown): error is RequestFailure {
  return error instanceof Error && typeof (error as Partial<RequestFailure>).status === 'number' && typeof (error as Partial<RequestFailure>).code === 'string';
}

/** A client error (4xx): the request itself was refused, so asking again gets the same answer. */
export function isClientError(error: unknown): boolean {
  return isRequestFailure(error) && error.status >= 400 && error.status < 500;
}

/** The API's messages are lowercase phrases; shown on their own, they read as sentences. */
export function sentence(message: string) {
  const text = message.charAt(0).toUpperCase() + message.slice(1);
  return /[.!?。؟]$/.test(text) ? text : `${text}.`;
}

/** What to say about a failed request: the API's message as a sentence, or a general one. */
export function failureText(error: unknown, text: Text): string {
  return isRequestFailure(error) ? sentence(error.message) : text('errors.didNotWork');
}

/** A failed request as a toast. For a mutation's `onError`. */
export function toastFailure(text: Text) {
  return (error: unknown) => void toast.error(failureText(error, text));
}
