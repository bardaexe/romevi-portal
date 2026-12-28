-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Server mods that no server may use (`features::mod_blocks`), and the reports about mods. An entry
-- names a file by its SHA-256, or a mod by its source, in every version. A lifted one stays, with
-- who lifted it.
CREATE TABLE mod_blocks (
    id          uuid PRIMARY KEY,
    -- 64 lower-case hex digits: a package, or a file in one.
    sha256      text CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    -- `github:owner/repository` and the like, in lower case.
    mod_key     text CHECK (char_length(mod_key) <= 200),
    -- What it is called, for the staff.
    name        text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    -- What servers and players are told.
    why         text NOT NULL CHECK (why ~ '^[a-z_]{1,24}$'),
    -- For the staff only.
    reason      text NOT NULL CHECK (char_length(reason) BETWEEN 1 AND 1000),
    created_by  uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    lifted_by   uuid REFERENCES users (id) ON DELETE SET NULL,
    lifted_at   timestamptz,
    lift_reason text CHECK (char_length(lift_reason) <= 1000),
    CHECK ((sha256 IS NULL) <> (mod_key IS NULL))
);
CREATE UNIQUE INDEX mod_blocks_sha256 ON mod_blocks (sha256) WHERE lifted_at IS NULL AND sha256 IS NOT NULL;
CREATE UNIQUE INDEX mod_blocks_mod_key ON mod_blocks (mod_key) WHERE lifted_at IS NULL AND mod_key IS NOT NULL;

CREATE TABLE mod_reports (
    id          uuid PRIMARY KEY,
    reporter_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    name        text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 100),
    sha256      text CHECK (sha256 ~ '^[0-9a-f]{64}$'),
    mod_key     text CHECK (char_length(mod_key) <= 200),
    -- Where it was met, in the reporter's words: a server's name or address.
    server      text NOT NULL DEFAULT '' CHECK (char_length(server) <= 200),
    reason      text NOT NULL CHECK (reason ~ '^[a-z_]{1,24}$'),
    details     text NOT NULL DEFAULT '' CHECK (char_length(details) <= 1000),
    created_at  timestamptz NOT NULL DEFAULT now(),
    closed_at   timestamptz,
    closed_by   uuid REFERENCES users (id) ON DELETE SET NULL
);
CREATE UNIQUE INDEX mod_reports_open ON mod_reports (reporter_id, lower(name), coalesce(sha256, ''), coalesce(mod_key, '')) WHERE closed_at IS NULL;
CREATE INDEX mod_reports_queue ON mod_reports (created_at) WHERE closed_at IS NULL;
