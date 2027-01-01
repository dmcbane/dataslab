CREATE TABLE campaign (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    name TEXT NOT NULL
) STRICT;

CREATE TABLE characters (
    -- AUTOINCREMENT, so the id of a deleted character never comes back.
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1,
    -- Of `creation`. It changes apart from the version of this schema.
    format INTEGER NOT NULL,
    creation TEXT NOT NULL
) STRICT;
