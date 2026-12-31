-- An owner can explicitly confirm an exact excerpt. Never retain another copy
-- of the text or a destination account name. Discard these on recovery.
CREATE TABLE handoff_receipts(
    project INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    destination TEXT NOT NULL,
    message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
    fingerprint TEXT NOT NULL,
    quoted_bytes INTEGER NOT NULL CHECK(quoted_bytes BETWEEN 1 AND 15000),
    expires INTEGER NOT NULL,
    PRIMARY KEY(project,destination,message)
) STRICT;
CREATE INDEX delivered_source ON handoff_receipts(message);
CREATE INDEX delivered_expiry ON handoff_receipts(expires);
ALTER TABLE metadata ADD COLUMN confirmed_handoffs INTEGER NOT NULL DEFAULT 0;
ALTER TABLE metadata ADD COLUMN confirmed_tokens INTEGER NOT NULL DEFAULT 0;
