-- What a release was built from (release CI: its commits), so a build promoted from one channel
-- to the next keeps its number. Read by the release tooling only.
ALTER TABLE releases ADD COLUMN source text;
