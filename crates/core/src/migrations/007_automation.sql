-- Consent and provider identifiers remain inside the encrypted vault.
CREATE TABLE automation_grants(
 id INTEGER PRIMARY KEY,
 origin TEXT NOT NULL, account TEXT NOT NULL,
 project INTEGER NOT NULL REFERENCES projects(id),
 mode TEXT NOT NULL CHECK(mode IN ('manual','review','automatic')),
 include_manual INTEGER NOT NULL DEFAULT 0 CHECK(include_manual IN (0,1)),
 capture INTEGER NOT NULL CHECK(capture IN (0,1)),
 extract INTEGER NOT NULL CHECK(extract IN (0,1)),
 enabled INTEGER NOT NULL CHECK(enabled IN (0,1)),
 UNIQUE(origin,account)
) STRICT;
CREATE TABLE automation_sources(
 destination INTEGER NOT NULL REFERENCES automation_grants(id) ON DELETE CASCADE,
 source INTEGER NOT NULL REFERENCES automation_grants(id) ON DELETE CASCADE,
 PRIMARY KEY(destination,source)
) STRICT;
CREATE TABLE automation_conversations(
 conversation INTEGER PRIMARY KEY REFERENCES conversations(id) ON DELETE CASCADE,
 grant_id INTEGER NOT NULL REFERENCES automation_grants(id),
 remote TEXT NOT NULL, branch TEXT NOT NULL,
 revision INTEGER NOT NULL, digest TEXT NOT NULL,
 UNIQUE(grant_id,remote,branch)
) STRICT;
CREATE TABLE automation_messages(
 message INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE,
 conversation INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
 remote TEXT NOT NULL, revision INTEGER NOT NULL,
 UNIQUE(conversation,remote)
) STRICT;
CREATE TABLE automation_revisions(
 message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
 revision INTEGER NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL,
 timestamp INTEGER, PRIMARY KEY(message,revision)
) STRICT;
CREATE TABLE automation_claims(
 memory INTEGER PRIMARY KEY REFERENCES memories(id) ON DELETE CASCADE,
 message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
 grant_id INTEGER NOT NULL REFERENCES automation_grants(id),
 slot TEXT NOT NULL, managed_version INTEGER NOT NULL DEFAULT 1
) STRICT;
CREATE INDEX automation_claim_slot ON automation_claims(grant_id,slot);
CREATE TABLE automation_audit(
 id INTEGER PRIMARY KEY, grant_id INTEGER,
 action TEXT NOT NULL, timestamp INTEGER NOT NULL DEFAULT(unixepoch())
) STRICT;
-- An owner's deletion must not be undone by the next automatic observation.
CREATE TABLE automation_tombstones(
 grant_id INTEGER NOT NULL REFERENCES automation_grants(id), remote TEXT NOT NULL,
 branch TEXT NOT NULL, PRIMARY KEY(grant_id,remote,branch)
) STRICT;
CREATE TABLE automation_suppressed(
 grant_id INTEGER NOT NULL REFERENCES automation_grants(id), digest TEXT NOT NULL,
 PRIMARY KEY(grant_id,digest)
) STRICT;
ALTER TABLE metadata ADD COLUMN automation_epoch INTEGER NOT NULL DEFAULT 0;
