-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- What the signed list of server mods says (`features::mod_blocks`), and the reports about mods.
--
-- An entry names a file by its SHA-256 (a package, or a file in one), a mod by its page's address, a
-- creator as `github:name`, or a whole source as `vicemods`. A lifted one stays, with who lifted it.
CREATE TABLE mod_blocks (
    id          uuid PRIMARY KEY,
    kind        text NOT NULL CHECK (kind IN ('file', 'page', 'creator', 'source')),
    -- In lower case.
    value       text NOT NULL CHECK (char_length(value) BETWEEN 1 AND 300),
    -- What it is called.
    name        text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    -- What servers and players are told.
    why         text NOT NULL CHECK (char_length(why) BETWEEN 1 AND 200),
    -- For the staff only.
    reason      text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 1000),
    created_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    lifted_by   uuid REFERENCES users (id) ON DELETE SET NULL,
    lifted_at   timestamptz,
    lift_reason text CHECK (char_length(lift_reason) <= 1000)
);
CREATE UNIQUE INDEX mod_blocks_in_force ON mod_blocks (kind, value) WHERE lifted_at IS NULL;

-- One row: the list's serial, which every change raises, and how players sign in at Vice Mods (none
-- while Vice Mods gave us no client id).
CREATE TABLE mod_list (
    only_row       boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    serial         bigint NOT NULL,
    client_id      text,
    authorize_url  text,
    token_url      text
);
INSERT INTO mod_list (serial) VALUES (1);

CREATE TABLE mod_reports (
    id          uuid PRIMARY KEY,
    reporter_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name        text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    sha256      text CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    -- The mod's page, or its repository's.
    page        text CHECK (char_length(page) <= 300),
    -- Where it was met, in the reporter's words: a server's name or address.
    server      text NOT NULL DEFAULT '' CHECK (char_length(server) <= 200),
    reason      text NOT NULL CHECK (reason ~ '^[a-z_]{1,24}$'),
    details     text NOT NULL DEFAULT '' CHECK (char_length(details) <= 1000),
    created_at  timestamptz NOT NULL DEFAULT now(),
    closed_at   timestamptz,
    closed_by   uuid REFERENCES users (id) ON DELETE SET NULL
);
CREATE UNIQUE INDEX mod_reports_open ON mod_reports (reporter_id, lower(name), coalesce(sha256, ''), coalesce(page, '')) WHERE closed_at IS NULL;
CREATE INDEX mod_reports_queue ON mod_reports (created_at) WHERE closed_at IS NULL;
