-- Downloads: the dedicated server joins the launcher and the client build, and every release
-- names the system it is for ('any' when one file fits all).
ALTER TABLE releases DROP CONSTRAINT releases_product_check;
ALTER TABLE releases ADD CONSTRAINT releases_product_check CHECK (product IN ('launcher', 'build', 'server'));
ALTER TABLE releases ADD COLUMN platform text NOT NULL DEFAULT 'any'
    CHECK (platform IN ('windows', 'linux', 'macos', 'any'));
ALTER TABLE releases DROP CONSTRAINT releases_product_channel_version_key;
ALTER TABLE releases ADD CONSTRAINT releases_product_channel_platform_version_key UNIQUE (product, channel, platform, version);
DROP INDEX releases_latest;
CREATE INDEX releases_latest ON releases (product, channel, platform, published_at DESC);

-- Script versions: the owner's own name for a version and its notes; a withdrawn version is no
-- longer sent to servers, which get the newest one not withdrawn.
ALTER TABLE asset_versions ADD COLUMN label text CHECK (char_length(label) BETWEEN 1 AND 32);
ALTER TABLE asset_versions ADD COLUMN notes text NOT NULL DEFAULT '' CHECK (char_length(notes) <= 5000);
ALTER TABLE asset_versions ADD COLUMN withdrawn_at timestamptz;
CREATE UNIQUE INDEX asset_versions_label ON asset_versions (asset_id, lower(label)) WHERE label IS NOT NULL;
