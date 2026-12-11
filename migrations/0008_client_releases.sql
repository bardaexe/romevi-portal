-- The in-game client (romevi_client.dll and its Lua runtime) is published on its own, with its
-- own version series, apart from the game builds.
ALTER TABLE releases DROP CONSTRAINT releases_product_check;
ALTER TABLE releases ADD CONSTRAINT releases_product_check CHECK (product IN ('launcher', 'build', 'client', 'server'));
