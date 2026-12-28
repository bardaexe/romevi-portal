-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Vice Mods as a source has a switch of its own: it works with each player's own token there, before
-- Vice Mods gives ROME VI a client id (`features::mod_blocks`).
ALTER TABLE mod_list ADD COLUMN vicemods_on boolean NOT NULL DEFAULT false;
