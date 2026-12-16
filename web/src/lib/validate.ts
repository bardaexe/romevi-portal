// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// The same rules the API enforces, for instant feedback. The API stays the authority.

/** The length a username takes, in characters. */
export const USERNAME_MIN = 3;
export const USERNAME_MAX = 20;
/** The longest email address there can be (RFC 5321). */
const EMAIL_MAX = 254;
/** The length a password takes, in characters. */
const PASSWORD_MIN = 10;
const PASSWORD_MAX = 128;

export function usernameError(value: string): string | null {
  const name = value.trim().toLowerCase();
  if (!name) return null;
  if (name.length < USERNAME_MIN || name.length > USERNAME_MAX) return `Use ${USERNAME_MIN} to ${USERNAME_MAX} characters.`;
  if (!/^[a-z0-9_]+$/.test(name)) return 'Letters, digits and underscores only.';
  return null;
}

export function emailError(value: string): string | null {
  const trimmed = value.trim();
  if (!trimmed) return null;
  if (trimmed.length > EMAIL_MAX || !/^[^\s@<>(),;:\\"[\]]+@[^\s@<>(),;:\\"[\]]+\.[^\s@<>(),;:\\"[\]]+$/.test(trimmed)) return 'That is not an email address.';
  return null;
}

export function passwordError(value: string, username: string): string | null {
  if (!value) return null;
  const characters = [...value].length;
  if (characters < PASSWORD_MIN) return `${PASSWORD_MIN - characters} more character${PASSWORD_MIN - characters === 1 ? '' : 's'} needed.`;
  if (characters > PASSWORD_MAX) return `At most ${PASSWORD_MAX} characters.`;
  if (username && value.toLowerCase().includes(username.toLowerCase())) return 'It cannot contain your username.';
  return null;
}
