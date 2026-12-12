-- Profiles: a few lines about yourself, and who sees what on your profile page. Your nickname
-- and picture show everywhere you appear, so they have no setting.
ALTER TABLE users
    ADD COLUMN about text NOT NULL DEFAULT '' CHECK (char_length(about) <= 1000),
    ADD COLUMN show_about text NOT NULL DEFAULT 'everyone' CHECK (show_about IN ('everyone', 'friends', 'nobody')),
    ADD COLUMN show_servers text NOT NULL DEFAULT 'everyone' CHECK (show_servers IN ('everyone', 'friends', 'nobody')),
    -- Assets were private until now: their names show to friends until their owner says otherwise.
    ADD COLUMN show_assets text NOT NULL DEFAULT 'friends' CHECK (show_assets IN ('everyone', 'friends', 'nobody')),
    ADD COLUMN friend_requests text NOT NULL DEFAULT 'everyone' CHECK (friend_requests IN ('everyone', 'nobody')),
    -- Direct messages and being added to groups: only ever from friends.
    ADD COLUMN messages text NOT NULL DEFAULT 'friends' CHECK (messages IN ('friends', 'nobody'));

-- Conversations: direct (two friends) and groups (an owner and the friends they added). The
-- messages themselves live in Stream Chat; these rows say who may read and write.
CREATE TABLE conversations (
    id         uuid PRIMARY KEY,
    kind       text NOT NULL CHECK (kind IN ('direct', 'group')),
    -- Groups: their name and owner. Deleting the owner's account deletes the group.
    name       text CHECK (name IS NULL OR char_length(name) BETWEEN 1 AND 48),
    owner_id   uuid REFERENCES users (id) ON DELETE CASCADE,
    -- Direct: the two people's ids, the lower first, so a pair has one conversation.
    pair       text UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((kind = 'direct') = (pair IS NOT NULL)),
    CHECK ((kind = 'group') = (owner_id IS NOT NULL AND name IS NOT NULL))
);
CREATE INDEX conversations_owner ON conversations (owner_id) WHERE owner_id IS NOT NULL;

CREATE TABLE conversation_members (
    conversation_id uuid NOT NULL REFERENCES conversations (id) ON DELETE CASCADE,
    user_id         uuid NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    joined_at       timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (conversation_id, user_id)
);
CREATE INDEX conversation_members_user ON conversation_members (user_id);
