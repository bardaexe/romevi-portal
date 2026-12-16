// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import { reach } from './reach';

describe('reachability', () => {
  it('online servers the portal could not reach say so', () => {
    expect(reach({ online: false, reachable: false, probe_error: null })).toBe('offline');
    expect(reach({ online: false, reachable: false, probe_error: 'refused' })).toBe('offline');
    expect(reach({ online: true, reachable: false, probe_error: null })).toBe('checking');
    expect(reach({ online: true, reachable: false, probe_error: 'timed out' })).toBe('unreachable');
    expect(reach({ online: true, reachable: true, probe_error: null })).toBe('reachable');
    expect(reach({ online: true, reachable: true, probe_error: 'timed out' })).toBe('reachable');
  });
});
