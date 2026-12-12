-- When the account last read its friends list (the portal and the launcher do every 30 s while
-- open): friends see it as online for a few minutes after. Written at most once a minute.
ALTER TABLE users ADD COLUMN seen_at timestamptz;
