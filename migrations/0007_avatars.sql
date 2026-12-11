-- Profile pictures. `avatar` names the current picture: a random tag, new on every change, so
-- its address (and the object avatars/<user>/<tag>.png in storage) never needs revalidating.
ALTER TABLE users ADD COLUMN avatar text CHECK (avatar IS NULL OR avatar ~ '^[0-9a-f]{16}$');
