-- The owner's account, @root, is an admin and a developer (Dev channel, developer tools).
-- Applied once, on the deploy that brings it; roles stay editable on the Users page after.
UPDATE users
SET roles = ARRAY(SELECT DISTINCT r FROM unnest(roles || ARRAY['admin', 'developer']) AS r ORDER BY r),
    updated_at = now()
WHERE username = 'root';
