use rusqlite::Connection;
use std::path::Path;

/// Each entry moves the database up one version. Only ever add to the end.
const MIGRATIONS: &[&str] = &[
    "
CREATE TABLE users (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  email TEXT NOT NULL UNIQUE,
  password TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE TABLE sessions (
  token TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at TEXT NOT NULL
);
CREATE TABLE resets (
  token TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at TEXT NOT NULL
);
CREATE TABLE groups (
  id INTEGER PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  about TEXT NOT NULL,
  join_code TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL
);
CREATE TABLE members (
  group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('organiser','member')),
  PRIMARY KEY (group_id, user_id)
);
CREATE INDEX members_by_user ON members(user_id);
CREATE TABLE drives (
  id INTEGER PRIMARY KEY,
  group_id INTEGER NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  about TEXT NOT NULL,
  unit TEXT NOT NULL,
  goal REAL,
  starts_on TEXT NOT NULL,
  ends_on TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE INDEX drives_by_group ON drives(group_id);
CREATE TABLE proofs (
  id INTEGER PRIMARY KEY,
  code TEXT NOT NULL UNIQUE,
  drive_id INTEGER NOT NULL REFERENCES drives(id) ON DELETE CASCADE,
  user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
  person_name TEXT,
  person_salt TEXT,
  amount REAL NOT NULL,
  note TEXT NOT NULL,
  done_on TEXT NOT NULL,
  is_public INTEGER NOT NULL,
  has_photo INTEGER NOT NULL DEFAULT 1,
  photo_sha TEXT NOT NULL,
  copy_sha TEXT NOT NULL,
  look TEXT NOT NULL,
  taken_on TEXT,
  status TEXT NOT NULL DEFAULT 'pending'
    CHECK (status IN ('pending','approved','rejected','revoked')),
  review_note TEXT NOT NULL DEFAULT '',
  reviewer_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
  sent_at TEXT NOT NULL,
  reviewed_at TEXT
);
CREATE INDEX proofs_by_drive ON proofs(drive_id, status);
CREATE INDEX proofs_by_user ON proofs(user_id);
CREATE TABLE record (
  seq INTEGER PRIMARY KEY,
  body TEXT NOT NULL,
  prev TEXT NOT NULL,
  hash TEXT NOT NULL UNIQUE,
  ref TEXT NOT NULL
);
CREATE INDEX record_by_ref ON record(ref);
CREATE TRIGGER record_no_update BEFORE UPDATE ON record
  BEGIN SELECT RAISE(ABORT, 'the record is append-only'); END;
CREATE TRIGGER record_no_delete BEFORE DELETE ON record
  BEGIN SELECT RAISE(ABORT, 'the record is append-only'); END;
CREATE TABLE anchors (
  seq INTEGER PRIMARY KEY REFERENCES record(seq),
  hash TEXT NOT NULL,
  network TEXT NOT NULL,
  digest TEXT NOT NULL,
  at TEXT NOT NULL
);
",
    "
ALTER TABLE users ADD COLUMN notify INTEGER NOT NULL DEFAULT 0;
CREATE TABLE confirms (
  token TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  expires_at TEXT NOT NULL
);
",
    "
-- What the member sent, kept only when the organiser approved a different amount.
ALTER TABLE proofs ADD COLUMN claimed REAL;
",
    "
-- An optional photo of the same place before the work.
ALTER TABLE proofs ADD COLUMN before_sha TEXT;
ALTER TABLE proofs ADD COLUMN before_copy TEXT;
ALTER TABLE proofs ADD COLUMN before_look TEXT;
",
    "
-- People who did the work together with whoever sent the proof. Each added themselves.
CREATE TABLE team (
  -- Never used twice, so a list of ids always means the same people.
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  proof_id INTEGER NOT NULL REFERENCES proofs(id) ON DELETE CASCADE,
  user_id INTEGER REFERENCES users(id) ON DELETE SET NULL,
  name TEXT,
  salt TEXT,
  UNIQUE (proof_id, user_id)
);
CREATE INDEX team_by_user ON team(user_id);
",
    "
-- Made up by the sender's phone, so sending the same proof twice saves it once.
ALTER TABLE proofs ADD COLUMN send_key TEXT;
CREATE UNIQUE INDEX proofs_by_key ON proofs(user_id, send_key);
-- The proof that was sent in place of this rejected one.
ALTER TABLE proofs ADD COLUMN next_code TEXT;
",
];

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA secure_delete=ON;",
    )?;
    let have: usize = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(have) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
    }
    Ok(conn)
}

/// Deleted names and photos' details also leave the file the database writes ahead to.
pub fn scrub(c: &Connection) {
    if let Err(e) = c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())) {
        eprintln!("error: could not clear the write-ahead file: {e}");
    }
}
