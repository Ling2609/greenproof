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
/// Organisers also get emails, to tell apart two people with the same name.
pub fn list(
    c: &Connection,
    proof: i64,
    viewer: Option<&User>,
    organiser: bool,
) -> rusqlite::Result<Vec<Value>> {
    c.prepare(
        "SELECT t.id, t.name, t.salt, t.user_id, u.email FROM team t LEFT JOIN users u ON u.id = t.user_id
         WHERE t.proof_id = ? ORDER BY t.id",
    )?
    .query_map([proof], |r| {
        Ok(json!({
            "id": r.get::<_, i64>(0)?, "name": r.get::<_, Option<String>>(1)?,
            "salt": r.get::<_, Option<String>>(2)?,
            "email": if organiser { r.get::<_, Option<String>>(4)? } else { None },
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

/// The ids of everyone on it, to notice a change between looking and approving.
pub fn ids(c: &Connection, proof: i64) -> rusqlite::Result<Vec<i64>> {
    c.prepare("SELECT id FROM team WHERE proof_id = ? ORDER BY id")?
        .query_map([proof], |r| r.get(0))?
        .collect()
}

/// Someone sending a rejected proof again keeps the people who were on it and are
/// still in the group. Each gets a new salt: with the old one, a name taken off one
/// proof could be worked out from the other.
pub fn carry_over(c: &Connection, from: i64, to: i64) -> rusqlite::Result<()> {
    let people = c
        .prepare(
            "SELECT t.user_id, t.name FROM team t JOIN proofs p ON p.id = t.proof_id JOIN drives d ON d.id = p.drive_id
             JOIN members m ON m.group_id = d.group_id AND m.user_id = t.user_id
             WHERE t.proof_id = ? ORDER BY t.id",
        )?
        .query_map([from], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (user, name) in people {
        c.execute(
            "INSERT INTO team (proof_id, user_id, name, salt) VALUES (?,?,?,?)",
            params![to, user, name, token()],
        )?;
    }
    Ok(())
}

/// Someone who leaves a group comes off its proof that isn't approved yet.
pub fn leave(c: &Connection, group: i64, user: i64) -> rusqlite::Result<usize> {
    c.execute(
        "DELETE FROM team WHERE user_id = ?2 AND proof_id IN
           (SELECT p.id FROM proofs p JOIN drives d ON d.id = p.drive_id
            WHERE d.group_id = ?1 AND p.status IN ('pending','rejected'))",
        [group, user],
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
    out["status"] = json!(p.status);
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
    let others: i64 = db.query_row(
        "SELECT count(*) FROM members m WHERE m.group_id = ?1 AND m.role = 'organiser' AND m.user_id <> ?2
           AND m.user_id IS NOT ?3 AND NOT EXISTS (SELECT 1 FROM team t WHERE t.proof_id = ?4 AND t.user_id = m.user_id)",
        params![p.group, u.id, p.user, p.id],
        |r| r.get(0),
    )?;
    if others == 0 && role(&db, p.group, Some(&u))?.as_deref() == Some("organiser") {
        return Err(conflict(
            "You are the only organiser left who can check this proof, so you can't be on it too.",
        ));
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
