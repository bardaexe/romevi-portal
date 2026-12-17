-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Reaching a server behind a router (`features::invites`).
--
-- server_leases.reach: who the server lets in, as its server.cfg says (`sv_reach`): `home` (its
--   own network only: never listed, no invites), `friends` (invite codes, not listed) or
--   `everyone` (listed and invites). Null from older servers, read as `everyone`.
-- server_leases.outside_port: the UDP port the server's router gives its socket outside, as a
--   STUN server saw it; players joining by invite connect there. Null until the server reports it.
ALTER TABLE server_leases
    ADD COLUMN reach text CHECK (reach IN ('home', 'friends', 'everyone')),
    ADD COLUMN outside_port integer CHECK (outside_port BETWEEN 1 AND 65535);

-- Invite codes an owner made on the server's console. Only the code's SHA-256 is kept (the code
-- is 60 random bits, shown once); a code works until it expires or is revoked.
CREATE TABLE server_invites (
    id          uuid PRIMARY KEY,
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    code_hash   bytea NOT NULL UNIQUE CHECK (octet_length(code_hash) = 32),
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    revoked_at  timestamptz
);
CREATE INDEX server_invites_server ON server_invites (server_id, expires_at);

-- Who used a code: lets that player ask the server for punches for a while.
CREATE TABLE server_invite_grants (
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    expires_at  timestamptz NOT NULL,
    PRIMARY KEY (user_id, server_id)
);
CREATE INDEX server_invite_grants_expiry ON server_invite_grants (expires_at);

-- A player's game asking a server to knock on its address outside (hole punching). The server
-- takes each once (`served_at`); rows live a minute.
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
