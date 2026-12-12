-- A server's page is set by its owner in the portal, no longer by its server.cfg: the name players
-- see is the server's own name again. Pictures keep only their tag; the SHA-256 of the file a
-- server sent is no longer used.
ALTER TABLE servers DROP COLUMN hostname;
UPDATE servers SET pictures = (
    SELECT coalesce(jsonb_object_agg(kind, jsonb_build_object('tag', value ->> 'tag')), '{}'::jsonb)
    FROM jsonb_each(pictures) AS p(kind, value)
    WHERE value ? 'tag'
) WHERE pictures <> '{}'::jsonb;
