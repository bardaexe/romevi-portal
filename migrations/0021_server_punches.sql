-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Reaching a server behind a router (`features::punches`).
--
-- server_leases.outside_port: the UDP port the server's router gives its socket outside, when
--   two STUN servers saw it the same (players can punch through that router); null otherwise,
--   and from older servers. A server with one is listed even when the probe cannot get in, and
--   players connect to this port.
ALTER TABLE server_leases
    ADD COLUMN outside_port integer CHECK (outside_port BETWEEN 1 AND 65535);

-- A player's game asking a server in the list to knock on its address outside (hole punching).
-- The server takes each once (`served_at`); rows live a minute.
CREATE TABLE server_punches (
    id          uuid PRIMARY KEY,
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    address     inet NOT NULL,
    port        integer NOT NULL CHECK (port BETWEEN 1 AND 65535),
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    served_at   timestamptz
);
CREATE INDEX server_punches_waiting ON server_punches (server_id, created_at) WHERE served_at IS NULL;
CREATE INDEX server_punches_expiry ON server_punches (expires_at);
