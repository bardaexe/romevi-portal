-- Launcher sign-in (OAuth 2.0 for native apps, RFC 8252, with PKCE) and the community benchmark.

-- A one-time code the portal hands the launcher's loopback address after the player approves.
-- Only its hash is kept; it is exchanged once, with the verifier of `challenge`, within minutes.
CREATE TABLE launcher_codes (
    code_hash          bytea PRIMARY KEY CHECK (octet_length(code_hash) = 32),
    user_id            uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    challenge          text NOT NULL CHECK (char_length(challenge) = 43),
    redirect           text NOT NULL CHECK (char_length(redirect) <= 64),
    expires_at         timestamptz NOT NULL
);

-- A launcher's sign-in. Its token works only on the launcher's own endpoints (bench, sign-out,
-- who am I, later game tickets), never on the browser API, so a stolen launcher token cannot
-- change a password or delete an account. It lapses after a period without use.
CREATE TABLE launcher_tokens (
    id                 uuid PRIMARY KEY,
    token_hash         bytea NOT NULL UNIQUE CHECK (octet_length(token_hash) = 32),
    user_id            uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    device             text CHECK (char_length(device) <= 64),
    created_at         timestamptz NOT NULL DEFAULT now(),
    last_seen_at       timestamptz NOT NULL DEFAULT now(),
    expires_at         timestamptz NOT NULL
);
CREATE INDEX launcher_tokens_user ON launcher_tokens (user_id);
CREATE INDEX launcher_tokens_expiry ON launcher_tokens (expires_at);

-- One measured session (bench-v2). One row per (account, contribution key); a newer
-- submission under the same key replaces the older. `fps` is the payload's fps object as text,
-- for refusing the same readings sent from another account.
CREATE TABLE bench_contributions (
    id                 uuid PRIMARY KEY,
    user_id            uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    contribution_key   text NOT NULL CHECK (char_length(contribution_key) <= 1024),
    channel            text NOT NULL CHECK (channel IN ('release', 'beta', 'alpha', 'dev')),
    build              text NOT NULL CHECK (char_length(build) <= 80),
    fps                text,
    payload            jsonb NOT NULL,
    created_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (user_id, contribution_key)
);
CREATE INDEX bench_contributions_build ON bench_contributions (channel, build);

-- Accounts whose benchmark data a moderator removed; their submissions are refused.
CREATE TABLE bench_exclusions (
    user_id            uuid PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    created_at         timestamptz NOT NULL DEFAULT now()
);
