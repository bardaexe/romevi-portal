-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- macOS is dropped from the portal (owner's decision, 2026-12-20): its releases go, and so do the
-- shared benchmark sessions measured on macOS, which the bench no longer accepts. The API refuses
-- a macOS release on publish; the platform check of migration 6 is left as it is, so the old and
-- the new API run against the same schema while a deploy overlaps.
DELETE FROM releases WHERE platform = 'macos';
DELETE FROM bench_contributions WHERE payload ->> 'os' = 'macos';
