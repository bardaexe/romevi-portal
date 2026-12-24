-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Releases of ROME VI as a mod for other game runtimes (`features::releases`). The check only takes
-- one more product: every row there fits it.
ALTER TABLE releases DROP CONSTRAINT releases_product_check;
ALTER TABLE releases ADD CONSTRAINT releases_product_check CHECK (product IN ('launcher', 'build', 'client', 'server', 'guard', 'mod'));
