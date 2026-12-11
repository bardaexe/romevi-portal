-- The key the portal signs server join tickets with (Ed25519). Made on first start; the newest
-- signs, every one listed stays in the published key set so tickets in flight still verify.
CREATE TABLE signing_keys (
    kid        text PRIMARY KEY,
    secret     bytea NOT NULL CHECK (length(secret) = 32),
    created_at timestamptz NOT NULL DEFAULT now()
);
