-- Opaque attachments previously had no classification bit. Fail closed when
-- upgrading them. Keep indexed attachments aligned with their source.
ALTER TABLE files ADD COLUMN sensitive INTEGER NOT NULL DEFAULT 1 CHECK(sensitive IN (0,1));
ALTER TABLE files ADD COLUMN version INTEGER NOT NULL DEFAULT 1 CHECK(version>0);
ALTER TABLE files ADD COLUMN stored_at INTEGER;
UPDATE files SET sensitive=(SELECT sensitive FROM conversations c WHERE c.id=files.conversation)
    WHERE conversation IS NOT NULL;
WITH versions AS MATERIALIZED (
  SELECT id, row_number() OVER (PARTITION BY project,name ORDER BY id) AS v FROM files
)
UPDATE files SET version=(SELECT v FROM versions WHERE versions.id=files.id);
CREATE UNIQUE INDEX file_revisions ON files(project,name,version);
