CREATE TABLE projects(
 id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE,
 aliases TEXT NOT NULL DEFAULT '[]', updated INTEGER NOT NULL DEFAULT(unixepoch())
) STRICT;
CREATE TABLE conversations(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 project INTEGER NOT NULL REFERENCES projects(id),
 title TEXT NOT NULL, source TEXT NOT NULL, digest BLOB NOT NULL,
 sensitive INTEGER NOT NULL CHECK(sensitive IN (0,1)),
 updated INTEGER NOT NULL DEFAULT(unixepoch()),
 UNIQUE(project, digest)
) STRICT;
CREATE INDEX project_time ON conversations(project, updated DESC, id DESC);
CREATE TABLE messages(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 conversation INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
 role TEXT NOT NULL, content TEXT NOT NULL, timestamp INTEGER
) STRICT;
CREATE INDEX transcript ON messages(conversation, id);
-- Sensitive text has a separate vocabulary so it cannot affect public BM25 scores.
CREATE VIRTUAL TABLE share_idx USING fts5(body,title, content='',contentless_delete=1);
CREATE VIRTUAL TABLE local_idx USING fts5(body,title, content='',contentless_delete=1);
CREATE TABLE blobs(
 sha256 TEXT PRIMARY KEY, data BLOB NOT NULL
) STRICT;
CREATE TABLE files(
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 project INTEGER NOT NULL REFERENCES projects(id),
 name TEXT NOT NULL, sha256 TEXT NOT NULL REFERENCES blobs(sha256),
 protected INTEGER NOT NULL CHECK(protected IN (0,1)),
 conversation INTEGER UNIQUE REFERENCES conversations(id),
 UNIQUE(project, name, sha256)
) STRICT;
CREATE INDEX file_hash ON files(sha256);
CREATE TABLE metadata(id INTEGER PRIMARY KEY CHECK(id=1), last_backup INTEGER);
INSERT INTO metadata VALUES(1,NULL);
