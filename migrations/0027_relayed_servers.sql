-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Servers behind their owner's relay (`features::hosting`).
--
-- server_leases.relayed: the server's session asked to be reached through a relay its owner
--   hosts. The request's own address is then never stored: the lease's address is the
--   unspecified address until a heartbeat names the relay, and then the relay's. False for
--   every server that does not ask, older ones included.
ALTER TABLE server_leases
    ADD COLUMN relayed boolean NOT NULL DEFAULT false;
