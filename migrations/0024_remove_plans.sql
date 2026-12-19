-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Plans are gone: everything is free (owner's decision, 2026-12-19). This is the one migration
-- that drops, a stated one-time exception to the rule that migrations are additive: nothing has
-- read plans or users.plan_id since the release before this one, so the old and the new API
-- never overlap on them.
DROP TRIGGER plans_licenses ON plans;
DROP TRIGGER users_licenses ON users;
CREATE TRIGGER users_licenses AFTER UPDATE OF disabled_at ON users
    FOR EACH ROW WHEN (OLD.disabled_at IS DISTINCT FROM NEW.disabled_at)
    EXECUTE FUNCTION licenses_announce();
ALTER TABLE users DROP COLUMN plan_id;
DROP TABLE plans;
