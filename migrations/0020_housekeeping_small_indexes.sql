-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Indexes for the housekeeping deletes (the API's `app::jobs`) of the small tables, which
-- otherwise read them whole: each delete finds its expired rows by the column indexed here.
-- These tables hold days of rows (email tokens 7 days, profile requests 1 day) or few rows
-- (closed reports), so plain CREATE INDEX in the migration's transaction builds at once. The
-- audit log's index is in 0019.

CREATE INDEX IF NOT EXISTS email_tokens_expires ON email_tokens (expires_at);
CREATE INDEX IF NOT EXISTS profile_requests_expires ON profile_requests (expires_at);
CREATE INDEX IF NOT EXISTS reports_closed ON reports (closed_at) WHERE closed_at IS NOT NULL;
