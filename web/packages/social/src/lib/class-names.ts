// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { clsx, type ClassValue } from 'clsx';

export function classNames(...inputs: ClassValue[]) {
  return clsx(inputs);
}
