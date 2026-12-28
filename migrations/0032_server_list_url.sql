-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- A server whose owner reports it to another server list (`server_list` in its server.toml), or to
-- none: it runs and is joined as ever, and the public list leaves it out. Servers from before
-- say nothing of it and stay listed.
ALTER TABLE server_leases ADD COLUMN unlisted boolean NOT NULL DEFAULT false;
