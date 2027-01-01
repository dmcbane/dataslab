CREATE TABLE play (
    character INTEGER NOT NULL REFERENCES characters (id),
    -- From 1, without gaps. Deeds are only ever added.
    number INTEGER NOT NULL,
    -- Of `deed`.
    format INTEGER NOT NULL,
    deed TEXT NOT NULL,
    PRIMARY KEY (character, number)
) STRICT;
