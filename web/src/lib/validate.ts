// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The same rules the API enforces, for instant feedback. The API stays the authority.

export function usernameError(v: string): string | null {
  const s = v.trim().toLowerCase();
  if (!s) return null;
  if (s.length < 3 || s.length > 20) return 'Use 3 to 20 characters.';
  if (!/^[a-z0-9_]+$/.test(s)) return 'Letters, digits and underscores only.';
  return null;
}

export function emailError(v: string): string | null {
  const s = v.trim();
  if (!s) return null;
  if (s.length > 254 || !/^[^\s@<>(),;:\\"[\]]+@[^\s@<>(),;:\\"[\]]+\.[^\s@<>(),;:\\"[\]]+$/.test(s)) return 'That is not an email address.';
  return null;
}

export function passwordError(v: string, username: string): string | null {
  if (!v) return null;
  const n = [...v].length;
  if (n < 10) return `${10 - n} more character${10 - n === 1 ? '' : 's'} needed.`;
  if (n > 128) return 'At most 128 characters.';
  if (username && v.toLowerCase().includes(username.toLowerCase())) return 'It cannot contain your username.';
  return null;
}
