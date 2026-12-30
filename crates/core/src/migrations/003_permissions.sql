ALTER TABLE metadata ADD COLUMN privacy TEXT NOT NULL DEFAULT 'standard'
 CHECK(privacy IN ('standard','private_cloud','local_only'));
CREATE TABLE permissions(
 project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 client TEXT NOT NULL,
 access TEXT NOT NULL CHECK(access IN ('read','write','deny','ask')),
 expires INTEGER,
 PRIMARY KEY(project,client)
) STRICT;
CREATE TABLE exclusions(
 conversation INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
 client TEXT NOT NULL,
 PRIMARY KEY(conversation,client)
) STRICT;
CREATE TABLE category_exclusions(
 project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
 client TEXT NOT NULL, kind TEXT NOT NULL,
 PRIMARY KEY(project,client,kind)
) STRICT;
