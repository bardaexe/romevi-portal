-- Profile sharing with game servers (docs/api.md, "Profile sharing"). A server's script asks for
-- some of a player's profile fields; the player decides, per server and per field, in a prompt
-- the launcher and the game show, or later on the portal's privacy settings.

-- The player's decision for one field on one server: `shared` (the server gets it), `refused`
-- (it does not, and may ask again once a session), `never` (it does not, and may not ask again
-- until the player allows it on the portal). No row: undecided, so the server may ask.
CREATE TABLE profile_shares (
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    server_id  uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    field      text NOT NULL CHECK (field IN ('avatar', 'username', 'nickname', 'email', 'about')),
    decision   text NOT NULL CHECK (decision IN ('shared', 'refused', 'never')),
    decided_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, server_id, field)
);
CREATE INDEX profile_shares_server ON profile_shares (server_id);

-- A player's time on a server as their launcher reports it: a row each time the launcher gets a
-- join ticket for a listed server (`POST /launcher/join` with `server`). The newest row is where
-- the player is; a server may ask about a player only while it is theirs. `asked`: the fields
-- the player was prompted for in this session (at most once each).
CREATE TABLE play_sessions (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    server_id  uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    started_at timestamptz NOT NULL DEFAULT now(),
    asked      text[] NOT NULL DEFAULT '{}'
);
CREATE INDEX play_sessions_user ON play_sessions (user_id, started_at DESC);

-- A prompt in flight: the fields the server asked for (`fields`) and those the player is asked
-- about (`ask`). Settled when the player answers or dismisses it (`answered_at`), or when it
-- expires; the server then reads the answer for `fields` from the decisions.
CREATE TABLE profile_requests (
    id          uuid PRIMARY KEY,
    session_id  uuid NOT NULL REFERENCES play_sessions (id) ON DELETE CASCADE,
    user_id     uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    server_id   uuid NOT NULL REFERENCES servers (id) ON DELETE CASCADE,
    fields      text[] NOT NULL,
    ask         text[] NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    answered_at timestamptz
);
CREATE INDEX profile_requests_user ON profile_requests (user_id, created_at DESC);
CREATE INDEX profile_requests_server ON profile_requests (server_id);
