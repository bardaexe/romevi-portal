// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

import { describe, expect, it } from 'vitest';
import { PROFILE_FIELDS, shareSummary } from './sharing';

describe('profile sharing', () => {
  it('says what a server gets and may not ask for again', () => {
    expect(PROFILE_FIELDS.map(([field]) => field)).toEqual(['avatar', 'username', 'nickname', 'email', 'about']);
    expect(shareSummary({})).toBe('Gets nothing from your profile.');
    expect(shareSummary({ nickname: 'shared' })).toBe('Gets your nickname.');
    expect(shareSummary({ email: 'shared', avatar: 'shared', about: 'refused' })).toBe('Gets your picture and email address.');
    expect(shareSummary({ nickname: 'shared', avatar: 'never', email: 'never', about: 'never' })).toBe(
      "Gets your nickname. Won't ask again for your picture, email address and about text.",
    );
    expect(shareSummary({ username: 'refused', about: 'never' })).toBe("Gets nothing from your profile. Won't ask again for your about text.");
  });
});
