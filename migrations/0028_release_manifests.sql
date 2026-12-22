-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- A release's signed manifest (`features::releases::manifest`): a compact JWS, made once when the
-- release is registered. Null while the API has no release key, and for every release registered
-- before this.
ALTER TABLE releases ADD COLUMN manifest text;
