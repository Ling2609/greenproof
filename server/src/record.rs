//! The public record: an append-only list where each entry's hash covers the
//! entry before it. Changing or removing any old entry changes every hash after
//! it, so a copy (or a timestamp on Sui) of one hash pins everything before it.
//!
//! Entries hold no names. A person appears only as a hash of their name and a
//! random salt; deleting the salt makes that hash meaningless.

use crate::util::{now, sha256};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const START: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub seq: i64,
    pub prev: String,
    pub body: String,
    pub hash: String,
}

/// How a proof is named in the record. The proof's own code is a private link,
/// so the record carries a hash of it instead.
pub fn reference(code: &str) -> String {
    sha256(format!("proof:{code}").as_bytes())[..32].to_string()
}

pub fn person(salt: &str, name: &str) -> String {
    sha256(format!("{salt}:{name}").as_bytes())
}

pub fn link(prev: &str, body: &str) -> String {
    sha256(format!("{prev}\n{body}").as_bytes())
}

pub fn head(c: &Connection) -> rusqlite::Result<(i64, String)> {
    Ok(c.query_row(
        "SELECT seq, hash FROM record ORDER BY seq DESC LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .unwrap_or((0, START.into())))
}

/// Call inside the transaction that changes the proof.
pub fn append(c: &Connection, kind: &str, code: &str, facts: Value) -> rusqlite::Result<i64> {
    let (last, prev) = head(c)?;
    let seq = last + 1;
    let re = reference(code);
    let mut body = json!({ "seq": seq, "kind": kind, "ref": re, "at": now() });
    if let (Some(b), Value::Object(f)) = (body.as_object_mut(), facts) {
        b.extend(f);
    }
    let body = body.to_string();
    c.execute(
        "INSERT INTO record (seq, body, prev, hash, ref) VALUES (?,?,?,?,?)",
        params![seq, body, prev, link(&prev, &body), re],
    )?;
    Ok(seq)
}

fn list(c: &Connection, rest: &str, p: impl rusqlite::Params) -> rusqlite::Result<Vec<Entry>> {
    c.prepare(&format!("SELECT seq, prev, body, hash FROM record {rest}"))?
        .query_map(p, |r| {
            Ok(Entry {
                seq: r.get(0)?,
                prev: r.get(1)?,
                body: r.get(2)?,
                hash: r.get(3)?,
            })
        })?
        .collect()
}

pub fn all(c: &Connection) -> rusqlite::Result<Vec<Entry>> {
    list(c, "ORDER BY seq", [])
}

/// Every entry about one proof: its approval, then its withdrawal if there was one.
pub fn about(c: &Connection, reference: &str) -> rusqlite::Result<Vec<Entry>> {
    list(c, "WHERE ref = ? ORDER BY seq", [reference])
}

pub fn from(c: &Connection, seq: i64, max: i64) -> rusqlite::Result<Vec<Entry>> {
    list(c, "WHERE seq >= ? ORDER BY seq LIMIT ?", [seq, max])
}

/// Recomputes every hash. Returns the first entry that does not add up.
pub fn check(entries: &[Entry]) -> Result<(), String> {
    let mut prev = START.to_string();
    for (i, e) in entries.iter().enumerate() {
        let want = i as i64 + 1;
        let inside = serde_json::from_str::<Value>(&e.body)
            .ok()
            .and_then(|b| b["seq"].as_i64());
        if e.seq != want || inside != Some(want) {
            return Err(format!("entry {want} is missing or out of order"));
        }
        if e.prev != prev {
            return Err(format!("entry {want} does not follow the one before it"));
        }
        if link(&prev, &e.body) != e.hash {
            return Err(format!("entry {want} has been changed"));
        }
        prev = e.hash.clone();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain(n: i64) -> Vec<Entry> {
        let mut prev = START.to_string();
        (1..=n)
            .map(|seq| {
                let body = json!({"seq": seq, "amount": seq * 10}).to_string();
                let hash = link(&prev, &body);
                let e = Entry {
                    seq,
                    prev: prev.clone(),
                    body,
                    hash: hash.clone(),
                };
                prev = hash;
                e
            })
            .collect()
    }

    #[test]
    fn accepts_an_untouched_record() {
        assert!(check(&[]).is_ok());
        assert!(check(&chain(5)).is_ok());
    }

    #[test]
    fn catches_edits_removals_and_reordering() {
        let mut edited = chain(5);
        edited[2].body = edited[2].body.replace("30", "900");
        assert!(check(&edited).unwrap_err().contains("entry 3"));

        // Rehashing the edited entry only moves the break to the next one.
        edited[2].hash = link(&edited[2].prev, &edited[2].body);
        assert!(check(&edited).unwrap_err().contains("entry 4"));

        let mut removed = chain(5);
        removed.remove(1);
        assert!(check(&removed).is_err());

        let mut swapped = chain(5);
        swapped.swap(1, 2);
        assert!(check(&swapped).is_err());
    }
}
