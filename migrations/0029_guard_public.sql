-- The anti-cheat's public part: what the API must read without asking the guard service, none of it
-- about a PC. (0028 belongs to the release manifests, which are made at the same time.)

-- The accounts banned from every server, followed from the guard service. case_number null: not
-- banned (any more). change: the service's number of the change it was read with.
CREATE TABLE account_standing (
    account_id  uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    case_number bigint,
    since       timestamptz,
    category    text,
    change      bigint NOT NULL
);

-- One row once the guard service has been reached: the last change followed.
CREATE TABLE guard_sync (
    only_row    boolean PRIMARY KEY DEFAULT true CHECK (only_row),
    last_change bigint NOT NULL
);

-- Deleted accounts the guard service has not been told about yet.
CREATE TABLE guard_deletions (
    account_id uuid PRIMARY KEY,
    asked_at   timestamptz NOT NULL DEFAULT now()
);

-- Staff who review anti-cheat cases. A column of its own: `roles` goes into join tickets.
ALTER TABLE users ADD COLUMN guard_reviewer boolean NOT NULL DEFAULT false;

-- A server of the project's own tests: chosen when the license is made, never changed, never listed.
ALTER TABLE servers ADD COLUMN project_test boolean NOT NULL DEFAULT false
    CHECK (NOT (project_test AND listed));

-- What the running server asks of the anti-cheat: none, standard or strict.
ALTER TABLE server_leases ADD COLUMN guard text NOT NULL DEFAULT 'none';

CREATE INDEX IF NOT EXISTS audit_log_test_joins ON audit_log (created_at)
    WHERE action = 'guard.project_test_join';
