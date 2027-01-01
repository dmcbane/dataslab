CREATE TABLE events (
    character INTEGER NOT NULL REFERENCES characters (id),
    -- From 1, without gaps. Events are only ever added.
    number INTEGER NOT NULL,
    -- Of `event`.
    format INTEGER NOT NULL,
    event TEXT NOT NULL,
    PRIMARY KEY (character, number)
) STRICT;
