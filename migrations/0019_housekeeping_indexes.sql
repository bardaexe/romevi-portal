-- Copyright (c) 2026 ROME VI. All rights reserved.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary
--
-- Indexes for the housekeeping deletes (the API's `app::jobs`), which otherwise read these tables
-- whole: each delete finds its expired rows by the column indexed here.
--
-- Before deploying: these are plain CREATE INDEX statements, run in the migration's transaction,
-- and each blocks writes to its table while it builds. Check how large `audit_log` is (the
-- largest of the four); if building its index would hold sign-ins and other audited actions too
-- long, create it by hand first with CREATE INDEX CONCURRENTLY under the same name, and this
-- migration then leaves it as it is.

CREATE INDEX IF NOT EXISTS audit_log_created ON audit_log (created_at);
CREATE INDEX IF NOT EXISTS email_tokens_expires ON email_tokens (expires_at);
CREATE INDEX IF NOT EXISTS profile_requests_expires ON profile_requests (expires_at);
CREATE INDEX IF NOT EXISTS reports_closed ON reports (closed_at) WHERE closed_at IS NOT NULL;
