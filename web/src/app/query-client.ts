// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { createQueryClient } from '@romevi/social/queries';

/** The portal's queries behave as the shared package's: what is refetched when, failures as toasts. */
export const queryClient = createQueryClient();
