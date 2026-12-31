-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- A server's whitelist (`features::whitelist`): who may join while it is on. The server takes the
-- list from here, keeps it, and decides at its door.

-- One row once a server's whitelist was ever touched.
CREATE TABLE server_whitelists (
    server_id   uuid PRIMARY KEY REFERENCES servers (id) ON DELETE CASCADE,
    enabled     boolean NOT NULL DEFAULT false,
    -- What someone who is not on it reads; empty for the general words.
    message     text NOT NULL DEFAULT '',
    -- The server's server.toml keeps the list from being changed here (`[portal_control]`).
    locked      boolean NOT NULL DEFAULT false,
    -- Counts every change, so the server sees that it has an older list.
    changes     bigint NOT NULL DEFAULT 0,
    -- The revision the server took last; null while it never took one.
    taken       text
);

CREATE TABLE server_whitelist_entries (
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    -- For the staff alone: neither the player nor the server gets it.
    note        text NOT NULL DEFAULT '',
    ends_at     timestamptz,
    -- Null when it was the server's console, or their account is gone.
    added_by    uuid REFERENCES users (id) ON DELETE SET NULL,
    by_console  boolean NOT NULL DEFAULT false,
    added_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (server_id, user_id)
);
CREATE INDEX server_whitelist_entries_user ON server_whitelist_entries (user_id);
CREATE INDEX server_whitelist_entries_added_by ON server_whitelist_entries (added_by);

-- The server list shows which servers have one on that the server knows of (migration 0023). A new
-- row was never taken, so it changes nothing there.
CREATE TRIGGER server_whitelists_listing AFTER UPDATE ON server_whitelists
    FOR EACH ROW WHEN ((OLD.enabled AND OLD.taken IS NOT NULL)
        IS DISTINCT FROM (NEW.enabled AND NEW.taken IS NOT NULL))
    EXECUTE FUNCTION listing_announce();
