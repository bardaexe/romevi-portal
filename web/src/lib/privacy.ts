// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

/**
 * The privacy page's version (features/legal/pages/privacy.tsx). Raise it whenever what the page
 * says about the PC check or the PC's identifiers changes, and with it public/privacy.json: the API
 * reads that file before the anti-cheat may switch either on, and the service keeps the version.
 * (1 is the page of 13 December 2026, 2 the one without a choice about gameplay telemetry.)
 */
export const PRIVACY_VERSION = 3;

/** What the page covers that is switched on separately: each has a section of its own there. */
export const PRIVACY_COVERS = ['pc_check', 'identifiers'] as const;
