-- no-transaction
-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- The index for the audit log's housekeeping delete (the API's `app::jobs`), which otherwise
-- reads the whole table to find the rows older than 400 days.
--
-- `audit_log` grows with every sign-in and audited action, so its index is built CONCURRENTLY:
-- sign-ins and other writes go on while it builds. CREATE INDEX CONCURRENTLY cannot run in a
-- transaction or beside another statement, so this migration runs outside sqlx's transaction
-- (the first line above, which sqlx reads, must stay first) and holds this one statement. The
-- small tables' indexes are in 0020.
--
-- If a build is interrupted, PostgreSQL keeps an invalid index under this name and the next run
-- skips it (IF NOT EXISTS): drop it with DROP INDEX CONCURRENTLY audit_log_created and restart.

CREATE INDEX CONCURRENTLY IF NOT EXISTS audit_log_created ON audit_log (created_at);
