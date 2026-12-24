-- What people add to their profile. It is shown to everyone they share a workspace with and is not
-- end-to-end encrypted. `avatar` and `banner` are the version of each picture: 0 when there is
-- none, and a new number each time it changes, so clients know when to fetch it again.
ALTER TABLE users ADD COLUMN title TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN bio TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN color INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN avatar INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN banner INTEGER NOT NULL DEFAULT 0;
-- The custom status: an emoji, a line of text, when it ends (NULL: never) and do not disturb.
ALTER TABLE users ADD COLUMN status_emoji TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN status_text TEXT NOT NULL DEFAULT '';
ALTER TABLE users ADD COLUMN status_until INTEGER;
ALTER TABLE users ADD COLUMN status_busy INTEGER NOT NULL DEFAULT 0;

CREATE TABLE user_pictures (
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('avatar', 'banner')),
    mime TEXT NOT NULL,
    data BLOB NOT NULL,
    PRIMARY KEY (user_id, kind)
);

-- Which messages of a channel notify this member: 'all', 'mentions' or 'nothing'.
ALTER TABLE channel_members ADD COLUMN notify TEXT NOT NULL DEFAULT 'all';
