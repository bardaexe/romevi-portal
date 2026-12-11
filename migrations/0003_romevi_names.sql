-- The names channel takes the ROME VI name (it was lmp_names). Instances listen on the new
-- channel from the same release, so run this migration before starting them.
CREATE OR REPLACE FUNCTION users_announce_names() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM pg_notify('romevi_names', json_build_object(
        'username', lower(NEW.username::text),
        'email', lower(NEW.email::text))::text);
    RETURN NEW;
END $$;
