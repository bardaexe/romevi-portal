-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- ROME VI publishes two channels, Release and Dev: Alpha and Beta are retired. Their releases
-- and shared benchmark sessions go, and the channel checks take only the two left.
DELETE FROM releases WHERE channel IN ('alpha', 'beta');
DELETE FROM bench_contributions WHERE channel IN ('alpha', 'beta');

ALTER TABLE releases DROP CONSTRAINT releases_channel_check;
ALTER TABLE releases ADD CONSTRAINT releases_channel_check CHECK (channel IN ('release', 'dev'));

ALTER TABLE bench_contributions DROP CONSTRAINT bench_contributions_channel_check;
ALTER TABLE bench_contributions
    ADD CONSTRAINT bench_contributions_channel_check CHECK (channel IN ('release', 'dev'));
