-- Server pages. The dedicated server sends them from its server.cfg when it starts: its name
-- (sv_hostname), description, tags, region (a country's ISO 3166-1 two-letter code, or ''), extra
-- details (`sets <label> <value>`) and pictures. `pictures` maps icon (the logo) and banner to
-- {"tag", "source"}: tag names the
-- stored picture (servers/<server>/<kind>/<tag>.<png|jpg>, new on every change, so its address
-- never needs revalidating); source is the SHA-256 of the file the server sent, so an unchanged
-- file is not sent again.
ALTER TABLE servers
    ADD COLUMN hostname text CHECK (hostname IS NULL OR char_length(hostname) BETWEEN 1 AND 64),
    ADD COLUMN region   text NOT NULL DEFAULT '' CHECK (region ~ '^([A-Z]{2})?$'),
    ADD COLUMN details  jsonb NOT NULL DEFAULT '[]'
                        CHECK (jsonb_typeof(details) = 'array' AND jsonb_array_length(details) <= 12),
    ADD COLUMN pictures jsonb NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(pictures) = 'object');

-- The most players each hour, from heartbeats: the 24-hour peak is the largest of the last day.
CREATE TABLE server_player_hours (
    server_id uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    hour      timestamptz NOT NULL,
    peak      integer NOT NULL CHECK (peak >= 0),
    PRIMARY KEY (server_id, hour)
);

-- Who is playing where, as the server's heartbeat reports it. Current while seen_at is recent.
CREATE TABLE server_presence (
    user_id   uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    server_id uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    seen_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX server_presence_server ON server_presence (server_id);

-- Friends. A row is a request until accepted_at is set; then the two are friends. One row per
-- pair, whoever asked.
CREATE TABLE friendships (
    requester_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    addressee_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    accepted_at  timestamptz,
    created_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (requester_id, addressee_id),
    CHECK (requester_id <> addressee_id)
);
CREATE UNIQUE INDEX friendships_pair ON friendships (least(requester_id, addressee_id), greatest(requester_id, addressee_id));
CREATE INDEX friendships_addressee ON friendships (addressee_id);

-- A block ends any friendship and stops new requests either way.
CREATE TABLE blocks (
    blocker_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    blocked_id uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id),
    CHECK (blocker_id <> blocked_id)
);
CREATE INDEX blocks_blocked ON blocks (blocked_id);

-- Reports of players and servers, for staff. One open report per reporter and target.
CREATE TABLE reports (
    id            uuid PRIMARY KEY,
    reporter_id   uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    target_user   uuid REFERENCES users (id) ON DELETE CASCADE,
    target_server uuid REFERENCES servers (id) ON DELETE CASCADE,
    reason        text NOT NULL CHECK (reason ~ '^[a-z_]{1,24}$'),
    details       text NOT NULL DEFAULT '' CHECK (char_length(details) <= 1000),
    closed_at     timestamptz,
    closed_by     uuid REFERENCES users (id) ON DELETE SET NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    CHECK ((target_user IS NULL) <> (target_server IS NULL))
);
CREATE UNIQUE INDEX reports_open_user ON reports (reporter_id, target_user) WHERE closed_at IS NULL AND target_user IS NOT NULL;
CREATE UNIQUE INDEX reports_open_server ON reports (reporter_id, target_server) WHERE closed_at IS NULL AND target_server IS NOT NULL;
CREATE INDEX reports_open ON reports (created_at) WHERE closed_at IS NULL;
