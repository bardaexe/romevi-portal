// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { useEffect, useId, useSyncExternalStore } from 'react';
import { ApiError } from '@/lib/api';

// The password again before something dangerous. The API decides when; what it refused for that is
// done once the dialog (`ConfirmIdentity`) has the password, and nobody who asked notices.

/** How the API refuses what needs the password again, and an account that has none. */
const ASKS = ['confirmation_needed', 'no_password'];

class GivenUp extends Error {
  constructor() {
    super('Nothing was done: you did not enter your password.');
  }
}

interface Asking {
  answer: Promise<boolean>;
  settle: (isConfirmed: boolean) => void;
}

let asking: Asking | null = null;
/** The places that can show the dialog, the newest last: inside an open dialog, it has to be a part of that one. */
let places: string[] = [];
const listeners = new Set<() => void>();
const tell = () => listeners.forEach((listener) => listener());

function ask(): Promise<boolean> {
  if (!asking) {
    let settle: Asking['settle'] = () => {};
    const answer = new Promise<boolean>((resolve) => (settle = resolve));
    asking = { answer, settle };
    tell();
  }
  return asking.answer;
}

/** Ends the question: what waits for it goes on, or is given up. */
export function settle(isConfirmed: boolean) {
  asking?.settle(isConfirmed);
  asking = null;
  tell();
}

/** Does `run`, and does it again when it first needed the password. Given up, it fails with what `isGivenUp` knows. */
export async function withConfirmation<T>(run: () => Promise<T>): Promise<T> {
  for (;;) {
    try {
      return await run();
    } catch (error) {
      if (!(error instanceof ApiError && ASKS.includes(error.code)) || !places.length) throw error;
      if (!(await ask())) throw new GivenUp();
    }
  }
}

/** Whether someone closed the question instead of answering it: they know, so nothing needs to be said. */
export function isGivenUp(error: unknown) {
  return error instanceof GivenUp;
}

/** Whether the dialog is to be shown in the place that calls this. */
export function useIsAskedHere(): boolean {
  const place = useId();
  useEffect(() => {
    places = [...places, place];
    tell();
    return () => {
      places = places.filter((one) => one !== place);
      if (places.length) tell();
      else settle(false);
    };
  }, [place]);
  return useSyncExternalStore(subscribe, () => !!asking && places.at(-1) === place);
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}
