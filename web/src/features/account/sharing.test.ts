// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import { PROFILE_FIELDS, shareSummary } from './sharing';

describe('profile sharing', () => {
  it('says what a server gets and may not ask for again', () => {
    expect(PROFILE_FIELDS.map(([field]) => field)).toEqual(['email', 'about']);
    expect(shareSummary({})).toBe('Gets neither your email address nor your about text.');
    expect(shareSummary({ about: 'shared' })).toBe('Gets your about text.');
    expect(shareSummary({ email: 'shared', about: 'shared' })).toBe('Gets your email address and about text.');
    expect(shareSummary({ about: 'shared', email: 'never' })).toBe("Gets your about text. Won't ask again for your email address.");
    expect(shareSummary({ email: 'refused', about: 'never' })).toBe("Gets neither your email address nor your about text. Won't ask again for your about text.");
  });
});
