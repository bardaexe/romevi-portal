-- Copyright (c) 2026 ROME VI and the ROME VI contributors.
-- SPDX-License-Identifier: LicenseRef-ROMEVI-1.0
--
-- Notifications instead of polls: triggers announce what changed, and every API instance hears
-- it on its one LISTEN connection. Additive: two nullable columns, functions and triggers, which
-- an older API ignores.

-- What a lease last wrote of its players (hosting), so an unchanged list is not written again.
ALTER TABLE server_leases
    ADD COLUMN presence_hash bigint,
    ADD COLUMN presence_written_at timestamptz;

-- A punch was asked: every API instance wakes the server's waiting request.
CREATE FUNCTION server_punches_announce() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('romevi_punches', NEW.server_id::text);
    RETURN NULL;
END $$;
CREATE TRIGGER server_punches_announce AFTER INSERT ON server_punches
    FOR EACH ROW EXECUTE FUNCTION server_punches_announce();

-- Something the public server list shows changed: every API instance rebuilds its copy.
-- Identical notifications inside one transaction are sent once.
CREATE FUNCTION listing_announce() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('romevi_listing', '');
    RETURN NULL;
END $$;
CREATE TRIGGER server_leases_listing_rows AFTER INSERT OR DELETE ON server_leases
    FOR EACH ROW EXECUTE FUNCTION listing_announce();
-- A heartbeat or a probe that changes nothing players see matches no condition and sends nothing.
-- A probe that reaches a server again after three minutes without counts (fresh now, stale
-- before).
CREATE TRIGGER server_leases_listing AFTER UPDATE ON server_leases
    FOR EACH ROW WHEN (
        (OLD.players, OLD.max_players, OLD.outside_port, OLD.address, OLD.port, OLD.game_mode,
         OLD.version, OLD.transport_key, OLD.started_at, OLD.instance_id)
        IS DISTINCT FROM
        (NEW.players, NEW.max_players, NEW.outside_port, NEW.address, NEW.port, NEW.game_mode,
         NEW.version, NEW.transport_key, NEW.started_at, NEW.instance_id)
        OR (OLD.reachable_at IS NULL) IS DISTINCT FROM (NEW.reachable_at IS NULL)
        OR (NEW.reachable_at > now() - interval '3 minutes'
            AND OLD.reachable_at < now() - interval '3 minutes')
        OR (OLD.expires_at <= now() AND NEW.expires_at > now()))
    EXECUTE FUNCTION listing_announce();
CREATE TRIGGER servers_listing AFTER DELETE OR UPDATE OF name, description, tags, region,
        listed, pictures, upvotes, owner_id ON servers
    FOR EACH ROW EXECUTE FUNCTION listing_announce();
CREATE TRIGGER users_listing AFTER UPDATE OF nickname, disabled_at ON users
    FOR EACH ROW WHEN (OLD.nickname IS DISTINCT FROM NEW.nickname
        OR OLD.disabled_at IS DISTINCT FROM NEW.disabled_at)
    EXECUTE FUNCTION listing_announce();

-- A license key stopped (rotated, or its server deleted, also with its owner's account), or what
-- its lookup answers changed (the owner's account disabled or moved to another plan, a plan's
-- slots): every API instance drops what it keeps of it.
CREATE FUNCTION licenses_announce() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_TABLE_NAME = 'servers' THEN
        PERFORM pg_notify('romevi_licenses', 'server:' || OLD.id::text);
    ELSIF TG_TABLE_NAME = 'users' THEN
        PERFORM pg_notify('romevi_licenses', 'owner:' || OLD.id::text);
    ELSE
        PERFORM pg_notify('romevi_licenses', 'all');
    END IF;
    RETURN NULL;
END $$;
CREATE TRIGGER servers_licenses AFTER DELETE OR UPDATE OF license_hash, owner_id ON servers
    FOR EACH ROW EXECUTE FUNCTION licenses_announce();
CREATE TRIGGER users_licenses AFTER UPDATE OF disabled_at, plan_id ON users
    FOR EACH ROW WHEN (OLD.disabled_at IS DISTINCT FROM NEW.disabled_at
        OR OLD.plan_id IS DISTINCT FROM NEW.plan_id)
    EXECUTE FUNCTION licenses_announce();
CREATE TRIGGER plans_licenses AFTER UPDATE OF max_slots ON plans
    FOR EACH ROW WHEN (OLD.max_slots IS DISTINCT FROM NEW.max_slots)
    EXECUTE FUNCTION licenses_announce();
