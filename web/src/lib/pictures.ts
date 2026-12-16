// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

// Pictures people upload (profile pictures, server logos and banners): what the API takes.

export const PICTURE_TYPES = ['image/png', 'image/jpeg', 'image/webp', 'image/gif'];
/** The largest picture the API takes (4 MB). */
const PICTURE_MAX = 4 * 1024 * 1024;

/** Why the API would refuse this file, or null when it is a picture it takes. */
export function pictureProblem(file: File): string | null {
  if (!PICTURE_TYPES.includes(file.type)) return 'Choose a PNG, JPEG, WebP or GIF picture.';
  if (file.size > PICTURE_MAX) return 'That picture is over 4 MB. Choose a smaller one.';
  return null;
}
