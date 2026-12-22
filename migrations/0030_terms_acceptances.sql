-- The versions of the terms of use (/terms on the portal) each account agreed to, and when. The
-- newest version is the API's TERMS_VERSION (identity/terms.rs). Accounts made before the terms
-- have none and are asked at their next sign-in.
CREATE TABLE terms_acceptances (
    user_id     uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    version     integer NOT NULL,
    accepted_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, version)
);
