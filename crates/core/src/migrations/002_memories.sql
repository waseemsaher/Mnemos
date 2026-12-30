-- A memory owns one message. It cannot silently become an ordinary transcript.
CREATE TABLE memories(
    id INTEGER PRIMARY KEY REFERENCES conversations(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK(kind IN ('identity','project','episode','working','file','decision','preference','relationship')),
    status TEXT NOT NULL CHECK(status IN ('stated','decided','suggested','confirmed','inferred','outdated','question')),
    source_conversation INTEGER REFERENCES conversations(id) ON DELETE RESTRICT,
    pinned INTEGER NOT NULL CHECK(pinned IN (0,1)),
    confidence INTEGER NOT NULL CHECK(confidence BETWEEN 0 AND 100),
    expires INTEGER,
    created INTEGER NOT NULL DEFAULT(unixepoch()),
    version INTEGER NOT NULL DEFAULT 1,
    tags TEXT NOT NULL
) STRICT;
CREATE INDEX source_claims ON memories(source_conversation);
CREATE TABLE memory_versions(
    memory INTEGER NOT NULL REFERENCES memories(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    record TEXT NOT NULL,
    PRIMARY KEY(memory,version)
) STRICT;
