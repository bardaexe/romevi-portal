-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Until when a session counts as confirmed by the password (`identity::confirmed`): asked for
-- before anything dangerous. None for a new session.
ALTER TABLE sessions ADD COLUMN confirmed_until timestamptz;
