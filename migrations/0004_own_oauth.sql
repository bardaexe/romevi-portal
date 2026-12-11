-- The portal becomes its own OAuth 2.0 authorization server, and signs in with nothing else.
--
-- 1. Sign-in through Google, Discord and Steam is gone: accounts sign in with a password.
-- 2. The launcher's sign-in is a standard OAuth 2.0 authorization code grant with PKCE
--    (RFC 6749, RFC 7636, RFC 8252): short-lived access tokens and rotating refresh tokens.
-- 3. Assets are stored as uploaded (checked, not obfuscated or encrypted), so there is no
--    wrapped data key any more.

DROP TABLE identities;
DROP TABLE oauth_states;
DROP TABLE oauth_signups;

DROP TABLE launcher_codes;
DROP TABLE launcher_tokens;

-- A one-time authorization code. Only its hash is kept; it is exchanged once, by the client it
-- was issued to, with the verifier of `challenge` and the same redirect URI, within minutes.
CREATE TABLE oauth_codes (
    code_hash          bytea PRIMARY KEY CHECK (octet_length(code_hash) = 32),
    client_id          text NOT NULL CHECK (char_length(client_id) <= 64),
    user_id            uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    challenge          text NOT NULL CHECK (char_length(challenge) = 43),
    redirect_uri       text NOT NULL CHECK (char_length(redirect_uri) <= 255),
    scope              text NOT NULL CHECK (char_length(scope) <= 255),
    expires_at         timestamptz NOT NULL
);
CREATE INDEX oauth_codes_expiry ON oauth_codes (expires_at);

-- What a user approved for one client on one device: lives as long as its refresh token is used.
-- The refresh token rotates on every use; presenting the one before (`previous_refresh_hash`)
-- means it was copied, and ends the grant.
CREATE TABLE oauth_grants (
    id                     uuid PRIMARY KEY,
    user_id                uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    client_id              text NOT NULL CHECK (char_length(client_id) <= 64),
    scope                  text NOT NULL CHECK (char_length(scope) <= 255),
    device                 text CHECK (char_length(device) <= 64),
    refresh_hash           bytea NOT NULL UNIQUE CHECK (octet_length(refresh_hash) = 32),
    previous_refresh_hash  bytea UNIQUE CHECK (octet_length(previous_refresh_hash) = 32),
    created_at             timestamptz NOT NULL DEFAULT now(),
    last_seen_at           timestamptz NOT NULL DEFAULT now(),
    expires_at             timestamptz NOT NULL
);
CREATE INDEX oauth_grants_user ON oauth_grants (user_id);
CREATE INDEX oauth_grants_expiry ON oauth_grants (expires_at);

-- A short-lived access token, sent as `Authorization: Bearer`. Ends with its grant.
CREATE TABLE oauth_access_tokens (
    token_hash         bytea PRIMARY KEY CHECK (octet_length(token_hash) = 32),
    grant_id           uuid NOT NULL REFERENCES oauth_grants (id) ON DELETE CASCADE,
    expires_at         timestamptz NOT NULL
);
CREATE INDEX oauth_access_tokens_grant ON oauth_access_tokens (grant_id);
CREATE INDEX oauth_access_tokens_expiry ON oauth_access_tokens (expires_at);

ALTER TABLE asset_versions DROP COLUMN wrapped_key;
COMMENT ON TABLE assets IS 'Scripts uploaded by a user, checked and stored as uploaded, run only by that user''s servers.';
