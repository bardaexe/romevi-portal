-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- The server panel (`features::panel`). What an order carries (settings, secrets, console lines,
-- players, backups) is never in the database: only who may give orders, that they were given, and
-- the servers' hourly sums.

-- The people a server's owner added, and what each may do.
CREATE TABLE server_panel_people (
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    rights      text[] NOT NULL,
    added_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (server_id, user_id)
);
CREATE INDEX server_panel_people_user ON server_panel_people (user_id);

-- Every action: who, what (the order's kind), on what (a resource, a file's path, a command's name,
-- a player's number on that server) and what came of it. Kept 400 days.
CREATE TABLE server_panel_log (
    id          uuid PRIMARY KEY,
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    user_id     uuid REFERENCES users (id) ON DELETE SET NULL,
    action      text NOT NULL,
    target      text NOT NULL DEFAULT '',
    outcome     text NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX server_panel_log_server ON server_panel_log (server_id, id DESC);
CREATE INDEX server_panel_log_age ON server_panel_log (created_at);

-- The sums of one hour of one run of a server. A run sends its hour again as it grows; the row is
-- replaced. Numbers of the server as a whole, never of a player. Kept 400 days.
CREATE TABLE server_figures (
    server_id       uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    hour            timestamptz NOT NULL,
    run             uuid NOT NULL,
    seconds         integer NOT NULL DEFAULT 0,
    player_seconds  bigint NOT NULL DEFAULT 0,
    players_max     integer NOT NULL DEFAULT 0,
    joined          integer NOT NULL DEFAULT 0,
    left_quit       integer NOT NULL DEFAULT 0,
    left_crashed    integer NOT NULL DEFAULT 0,
    left_launcher   integer NOT NULL DEFAULT 0,
    left_lost       integer NOT NULL DEFAULT 0,
    answers         bigint NOT NULL DEFAULT 0,
    answer_micros   bigint NOT NULL DEFAULT 0,
    script_millis   bigint NOT NULL DEFAULT 0,
    memory_max      bigint NOT NULL DEFAULT 0,
    crashes         integer NOT NULL DEFAULT 0,
    PRIMARY KEY (server_id, hour, run)
);
CREATE INDEX server_figures_age ON server_figures (hour);
