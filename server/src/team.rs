//! People who did the work together share one proof, so it is counted once.
//! Nobody can add someone else: each person opens the link and adds themselves.

use crate::{
    App,
    auth::User,
    error::{Res, bad, conflict, denied, missing},
    groups::role,
    proofs::{Proof, find},
    record,
    util::token,
};
use axum::{
    Json,
    extract::{Path, State},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::sync::Arc;

const MOST: i64 = 30;

pub fn has(c: &Connection, proof: i64, user: i64) -> rusqlite::Result<bool> {
    c.prepare("SELECT 1 FROM team WHERE proof_id = ? AND user_id = ?")?
        .exists([proof, user])
}

/// Everyone on it besides the sender. A person who took their name off has none.
pub fn list(c: &Connection, proof: i64, viewer: Option<&User>) -> rusqlite::Result<Vec<Value>> {
    c.prepare("SELECT id, name, salt, user_id FROM team WHERE proof_id = ? ORDER BY id")?
        .query_map([proof], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "name": r.get::<_, Option<String>>(1)?,
                "salt": r.get::<_, Option<String>>(2)?,
                "you": viewer.is_some_and(|v| r.get(3) == Ok(Some(v.id))),
            }))
        })?
        .collect()
}

/// How the team goes into the public record: one hash for each person.
pub fn hashes(c: &Connection, proof: i64) -> rusqlite::Result<Vec<String>> {
    c.prepare("SELECT salt, name FROM team WHERE proof_id = ? ORDER BY id")?
        .query_map([proof], |r| {
            Ok(record::person(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?))
        })?
        .collect()
}

/// Someone sending a rejected proof again keeps the people who were on it.
pub fn carry_over(c: &Connection, from: &str, to: &str, owner: i64) -> rusqlite::Result<usize> {
    c.execute(
        "INSERT INTO team (proof_id, user_id, name, salt)
         SELECT n.id, t.user_id, t.name, t.salt FROM proofs n JOIN proofs o ON o.drive_id = n.drive_id
         JOIN team t ON t.proof_id = o.id
         WHERE n.code = ?2 AND o.code = ?1 AND o.user_id = ?3 AND o.status = 'rejected' ORDER BY t.id",
        params![from, to, owner],
    )
}

/// Takes a person off everything, for when they delete their account.
pub fn forget(c: &Connection, user: i64) -> rusqlite::Result<()> {
    c.execute(
        "DELETE FROM team WHERE user_id = ?
         AND proof_id IN (SELECT id FROM proofs WHERE status IN ('pending','rejected'))",
        [user],
    )?;
    c.execute(
        "UPDATE team SET name = NULL, salt = NULL, user_id = NULL WHERE user_id = ?",
        [user],
    )?;
    Ok(())
}

/// The proof, for a member of its group who was given the link.
fn open(c: &Connection, code: &str, u: &User) -> Res<Proof> {
    let p = find(c, code)?;
    if role(c, p.group, Some(u))?.is_none() {
        let group: String = c.query_row("SELECT name FROM groups WHERE id = ?", [p.group], |r| r.get(0))?;
        return Err(denied(format!(
            "Join {group} first. Ask an organiser for the invite link, then open this one again."
        )));
    }
    Ok(p)
}

pub async fn show(State(app): State<Arc<App>>, u: User, Path(code): Path<String>) -> Res<Json<Value>> {
    let db = app.db();
    let p = open(&db, &code, &u)?;
    let mut out = db.query_row(
        "SELECT p.person_name, p.amount, d.unit, p.done_on, d.title FROM proofs p JOIN drives d ON d.id = p.drive_id
         WHERE p.id = ?",
        [p.id],
        |r| {
            Ok(json!({
                "name": r.get::<_, Option<String>>(0)?, "amount": r.get::<_, f64>(1)?, "unit": r.get::<_, String>(2)?,
                "done_on": r.get::<_, String>(3)?, "drive": r.get::<_, String>(4)?,
            }))
        },
    )?;
    out["open"] = json!(p.status == "pending");
    out["on_it"] = json!(p.user == Some(u.id) || has(&db, p.id, u.id)?);
    Ok(Json(out))
}

pub async fn add_me(State(app): State<Arc<App>>, u: User, Path(code): Path<String>) -> Res<Json<Value>> {
    let db = app.db();
    let p = open(&db, &code, &u)?;
    if p.status != "pending" {
        return Err(conflict(
            "This proof has already been checked, so nobody can be added to it.",
        ));
    }
    if p.user == Some(u.id) {
        return Err(bad("You sent this proof, so your name is already on it."));
    }
    let n: i64 = db.query_row("SELECT count(*) FROM team WHERE proof_id = ?", [p.id], |r| {
        r.get(0)
    })?;
    if n >= MOST {
        return Err(conflict(format!(
            "A proof can have {MOST} people besides whoever sent it."
        )));
    }
    db.execute(
        "INSERT OR IGNORE INTO team (proof_id, user_id, name, salt) VALUES (?,?,?,?)",
        params![p.id, u.id, u.name, token()],
    )?;
    Ok(Json(json!({ "ok": true })))
}

/// People can take themselves off at any time. Until it's checked, whoever sent
/// the proof and the organisers can take off someone who wasn't there.
pub async fn remove(
    State(app): State<Arc<App>>,
    u: User,
    Path((code, id)): Path<(String, i64)>,
) -> Res<Json<Value>> {
    let db = app.db();
    let p = find(&db, &code)?;
    let who: Option<i64> = db
        .query_row(
            "SELECT user_id FROM team WHERE id = ? AND proof_id = ?",
            [id, p.id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| missing("Person"))?;
    let own = who == Some(u.id);
    if !own && p.user != Some(u.id) && role(&db, p.group, Some(&u))?.as_deref() != Some("organiser") {
        return Err(missing("Person"));
    }
    if matches!(p.status.as_str(), "pending" | "rejected") {
        db.execute("DELETE FROM team WHERE id = ?", [id])?;
    } else if own {
        // The record says how many people there were, so the place stays.
        db.execute(
            "UPDATE team SET name = NULL, salt = NULL, user_id = NULL WHERE id = ?",
            [id],
        )?;
    } else {
        return Err(conflict(
            "This proof has been checked. Only they can take their own name off now.",
        ));
    }
    Ok(Json(json!({ "ok": true })))
}
