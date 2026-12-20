-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- The game client's builds are versioned X.Y.Z on both channels again (the owner's decision,
-- 2026-12-20). The builds numbered 1, 2, 3, ... since 2026-12-12 continue the 0.1 series after
-- its newest version: build N becomes 0.1.(newest patch + N). The files stay where they are
-- (storage_key). Other products are untouched: the server keeps its build numbers.
UPDATE releases AS renamed
SET version = '0.1.' || (renamed.version::int + series.newest_patch)
FROM (
    SELECT COALESCE(MAX(split_part(version, '.', 3)::int), 0) AS newest_patch
    FROM releases
    WHERE product = 'client' AND version ~ '^0\.1\.(0|[1-9][0-9]{0,5})$'
) AS series
WHERE renamed.product = 'client' AND renamed.version ~ '^[1-9][0-9]{0,5}$';
