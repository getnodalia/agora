-- Pinned messages (per channel, shared) and saved messages (per person, private). Both hold only
-- ids: the text stays in the conversation's encrypted log, so the server learns which messages
-- were marked and never what they say.
CREATE TABLE pinned_messages (
    message_id  INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
    channel_id  INTEGER NOT NULL REFERENCES channels(id) ON DELETE CASCADE,
    pinned_by   INTEGER REFERENCES users(id) ON DELETE SET NULL,
    pinned_at   INTEGER NOT NULL
);
CREATE INDEX pinned_by_channel ON pinned_messages(channel_id, pinned_at DESC);

CREATE TABLE saved_messages (
    user_id     INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    message_id  INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    saved_at    INTEGER NOT NULL,
    PRIMARY KEY (user_id, message_id)
);
CREATE INDEX saved_by_user ON saved_messages(user_id, saved_at DESC);
