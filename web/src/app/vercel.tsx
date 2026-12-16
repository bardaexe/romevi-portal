// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { Analytics } from '@vercel/analytics/react';
import { SpeedInsights } from '@vercel/speed-insights/react';
import { initBotId } from 'botid/client/core';
import { PROTECTED_ROUTES } from '../../shared/protected-routes';

// Vercel's Web Analytics, Speed Insights and BotID: only on a Vercel build (vite.config.ts).
export const onVercel = import.meta.env.VITE_ON_VERCEL === '1';

/** Marks the forms BotID guards, so the website's proxy can check them (api/forward.ts). */
export function startBotId() {
  if (onVercel) initBotId({ protect: PROTECTED_ROUTES });
}

/** Page visits and loading speed, measured without cookies. */
export function VercelInsights() {
  if (!onVercel) return null;
  return (
    <>
      <Analytics />
      <SpeedInsights />
    </>
  );
}
