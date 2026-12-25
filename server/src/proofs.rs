use crate::{
    App,
    auth::{User, Visitor, forget},
    error::{Fail, Res, bad, broken, conflict, denied, missing},
    groups::role,
    off_thread, photo, record, team,
    util::{amount, code, latest_today, long_text, now, parse_date, tidy_code},
};
use axum::{
    Json,
    extract::{Multipart, Path, Query, State},
    http::header,
    response::IntoResponse,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, hash_map::Entry},
    path::PathBuf,
    sync::Arc,
};

/// For each photo.
pub const MAX_UPLOAD: usize = 20 << 20;

fn file(app: &App, code: &str, size: &str) -> PathBuf {
    app.photos.join(format!("{code}-{size}.jpg"))
}

pub fn remove_files(app: &App, code: &str) {
    for size in ["full", "thumb", "before"] {
        let f = file(app, code, size);
        if let Err(e) = std::fs::remove_file(&f)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("error: could not delete {}: {e}", f.display());
        }
    }
}

/// What a person fills in, besides the photo.
pub struct Claim {
    pub amount: f64,
    pub note: String,
    pub done_on: String,
    pub is_public: bool,
    /// The rejected proof that this one replaces.
    pub again: Option<String>,
    /// Made up by the sender's phone. The same key again means the same proof again.
    pub key: Option<String>,
}

/// Saves a proof that is waiting to be checked.
pub fn save(
    app: &App,
    u: &User,
    drive: i64,
    claim: Claim,
    p: photo::Photo,
    before: Option<photo::Photo>,
) -> Res<String> {
    let amount = amount(claim.amount)?;
    let note = long_text("The note", &claim.note, 0, 500)?;
    let done = parse_date(&claim.done_on).ok_or_else(|| bad("Pick the day you did it."))?;
    if done > latest_today() {
        return Err(bad("That day hasn't happened yet. Pick the day you did it."));
    }
    let db = app.db();
    let (group, starts, ends): (i64, String, String) = db
        .query_row(
            "SELECT group_id, starts_on, ends_on FROM drives WHERE id = ?",
            [drive],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| missing("Drive"))?;
    if role(&db, group, Some(u))?.is_none() {
        return Err(denied("Join this group before sending proof to it."));
    }
    if claim.done_on < starts || claim.done_on > ends {
        return Err(bad(format!(
            "This drive runs from {starts} to {ends}. Pick a day in between."
        )));
    }
    if let Some(key) = &claim.key {
        let sent = db
            .query_row(
                "SELECT code FROM proofs WHERE user_id = ? AND send_key = ?",
                params![u.id, key],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(code) = sent {
            return Ok(code);
        }
    }
    let old: Option<i64> = match &claim.again {
        Some(old) => db
            .query_row(
                "SELECT id FROM proofs WHERE code = ? AND user_id = ? AND drive_id = ? AND status = 'rejected'",
                params![tidy_code(old), u.id, drive],
                |r| r.get(0),
            )
            .optional()?,
        None => None,
    };
    if db
        .prepare("SELECT 1 FROM proofs o JOIN proofs n ON n.code = o.next_code WHERE o.id = ?")?
        .exists([old])?
    {
        return Err(conflict(
            "You already sent this proof again. Look for it on My proof.",
        ));
    }
    let again = db
        .prepare(
            "SELECT 1 FROM proofs WHERE drive_id = ? AND user_id = ? AND photo_sha = ? AND status IN ('pending','approved')",
        )?
        .exists(params![drive, u.id, p.photo_sha])?;
    if again {
        return Err(conflict("You already sent this photo to this drive."));
    }
    if before.as_ref().is_some_and(|b| b.photo_sha == p.photo_sha) {
        return Err(bad(
            "The before photo and the after photo are the same file. Choose a different one.",
        ));
    }
    let code = code(12);
    let put = |size, data: &[u8]| std::fs::write(file(app, &code, size), data);
    let saved = put("full", &p.full)
        .and_then(|_| put("thumb", &p.thumb))
        .and_then(|_| before.as_ref().map_or(Ok(()), |b| put("before", &b.full)))
        .map_err(broken)
        .and_then(|_| {
            Ok(db.execute(
                "INSERT INTO proofs (code, drive_id, user_id, person_name, person_salt, amount, note, done_on,
                   is_public, photo_sha, copy_sha, look, taken_on, sent_at,
                   before_sha, before_copy, before_look, send_key)
                 VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    code, drive, u.id, u.name, crate::util::token(), amount, note, claim.done_on,
                    claim.is_public, p.photo_sha, p.copy_sha, format!("{:016x}", p.look), p.taken_on, now(),
                    before.as_ref().map(|b| &b.photo_sha), before.as_ref().map(|b| &b.copy_sha),
                    before.as_ref().map(|b| format!("{:016x}", b.look)), claim.key
                ],
            )?)
        });
    if let Err(e) = saved {
        remove_files(app, &code);
        return Err(e);
    }
    if let Some(old) = old {
        team::carry_over(&db, old, db.last_insert_rowid())?;
        db.execute("UPDATE proofs SET next_code = ? WHERE id = ?", params![code, old])?;
    }
    Ok(code)
}

pub async fn send(
    State(app): State<Arc<App>>,
    u: User,
    Path(drive): Path<i64>,
    mut form: Multipart,
) -> Res<Json<Value>> {
    app.limit(format!("send {}", u.id), 60, 60)?;
    let mut claim = Claim {
        amount: 0.0,
        note: String::new(),
        done_on: String::new(),
        is_public: false,
        again: None,
        key: None,
    };
    let (mut data, mut before) = (None, None);
    let too_big = || {
        Fail(
            axum::http::StatusCode::PAYLOAD_TOO_LARGE,
            "That photo is over 20 MB. Choose a smaller one.".into(),
        )
    };
    let lost = |e: axum::extract::multipart::MultipartError| {
        if e.status() == axum::http::StatusCode::PAYLOAD_TOO_LARGE {
            too_big()
        } else {
            bad("The upload was cut off. Try again.")
        }
    };
    while let Some(f) = form.next_field().await.map_err(lost)? {
        let name = f.name().unwrap_or_default().to_string();
        if name == "photo" || name == "before" {
            let got = f.bytes().await.map_err(lost)?;
            if got.len() > MAX_UPLOAD {
                return Err(too_big());
            }
            *(if name == "photo" { &mut data } else { &mut before }) = Some(got).filter(|b| !b.is_empty());
            continue;
        }
        let v = f.text().await.map_err(lost)?;
        match name.as_str() {
            "amount" => claim.amount = v.parse().map_err(|_| bad("The amount must be a number."))?,
            "note" => claim.note = v,
            "done_on" => claim.done_on = v,
            "is_public" => claim.is_public = v == "true",
            "again" => claim.again = Some(v),
            "key" => claim.key = Some(v).filter(|k| (16..=64).contains(&k.len())),
            _ => {}
        }
    }
    let data = data.ok_or_else(|| bad("Add a photo."))?;
    let _turn = app.decoding.acquire().await.map_err(broken)?;
    let app2 = app.clone();
    let code = off_thread(move || {
        let p = photo::read(&data)?;
        let before = before.map(|b| photo::read(&b)).transpose()?;
        save(&app2, &u, drive, claim, p, before)
    })
    .await??;
    tell_organisers(&app, &code)?;
    Ok(Json(json!({ "code": code })))
}

pub struct Proof {
    pub id: i64,
    pub code: String,
    pub group: i64,
    pub user: Option<i64>,
    pub status: String,
}

pub fn find(c: &Connection, code: &str) -> Res<Proof> {
    c.query_row(
        "SELECT p.id, p.code, d.group_id, p.user_id, p.status
         FROM proofs p JOIN drives d ON d.id = p.drive_id WHERE p.code = ?",
        [tidy_code(code)],
        |r| {
            Ok(Proof {
                id: r.get(0)?,
                code: r.get(1)?,
                group: r.get(2)?,
                user: r.get(3)?,
                status: r.get(4)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| missing("Proof"))
}

/// Unapproved proofs exist only for the people on them and the group's organisers.
fn visible(c: &Connection, code: &str, v: Option<&User>) -> Res<Proof> {
    let p = find(c, code)?;
    let theirs = match v {
        Some(u) => p.user == Some(u.id) || team::has(c, p.id, u.id)?,
        None => false,
    };
    if matches!(p.status.as_str(), "approved" | "revoked")
        || theirs
        || role(c, p.group, v)?.as_deref() == Some("organiser")
    {
        Ok(p)
    } else {
        Err(missing("Proof"))
    }
}

pub async fn show(
    State(app): State<Arc<App>>,
    Visitor(v): Visitor,
    Path(code): Path<String>,
) -> Res<Json<Value>> {
    let db = app.db();
    let p = visible(&db, &code, v.as_ref())?;
    let mut out = db.query_row(
        "SELECT p.person_name, p.person_salt, p.amount, d.unit, p.note, p.done_on, p.has_photo, p.photo_sha,
           p.copy_sha, p.review_note, p.sent_at, p.reviewed_at, d.id, d.title, g.slug, g.name, p.is_public, p.claimed,
           p.before_sha, p.before_copy, (SELECT n.code FROM proofs n WHERE n.code = p.next_code)
         FROM proofs p JOIN drives d ON d.id = p.drive_id JOIN groups g ON g.id = d.group_id WHERE p.id = ?",
        [p.id],
        |r| {
            Ok(json!({
                "code": p.code, "status": p.status,
                "name": r.get::<_, Option<String>>(0)?, "salt": r.get::<_, Option<String>>(1)?,
                "amount": r.get::<_, f64>(2)?, "unit": r.get::<_, String>(3)?, "note": r.get::<_, String>(4)?,
                "done_on": r.get::<_, String>(5)?, "has_photo": r.get::<_, bool>(6)?,
                "photo_sha": r.get::<_, String>(7)?, "copy_sha": r.get::<_, String>(8)?,
                "review_note": r.get::<_, String>(9)?, "sent_at": r.get::<_, String>(10)?,
                "reviewed_at": r.get::<_, Option<String>>(11)?,
                "drive": { "id": r.get::<_, i64>(12)?, "title": r.get::<_, String>(13)? },
                "group": { "slug": r.get::<_, String>(14)?, "name": r.get::<_, String>(15)? },
                "is_public": r.get::<_, bool>(16)?, "claimed": r.get::<_, Option<f64>>(17)?,
                "before_sha": r.get::<_, Option<String>>(18)?, "before_copy": r.get::<_, Option<String>>(19)?,
                "next": r.get::<_, Option<String>>(20)?,
            }))
        },
    )?;
    let yours = v.as_ref().is_some_and(|u| p.user == Some(u.id));
    let organiser = role(&db, p.group, v.as_ref())?.as_deref() == Some("organiser");
    let mates = team::list(&db, p.id, v.as_ref(), organiser)?;
    let mate = mates.iter().any(|m| m["you"] == true);
    if !yours && !mate && !organiser {
        // A corrected amount is between the member and the organisers. Why an
        // approval was withdrawn is for everyone.
        out["claimed"] = Value::Null;
        if p.status == "approved" {
            out["review_note"] = json!("");
        }
    }
    out["yours"] = json!(yours);
    out["organiser"] = json!(organiser);
    out["team"] = mates.into();
    out["ref"] = json!(record::reference(&p.code));
    Ok(Json(out))
}

pub async fn picture(
    State(app): State<Arc<App>>,
    Visitor(v): Visitor,
    Path((code, size)): Path<(String, String)>,
) -> Res<impl IntoResponse> {
    if !["full", "thumb", "before"].contains(&size.as_str()) {
        return Err(missing("Photo"));
    }
    let path = {
        let p = visible(&app.db(), &code, v.as_ref())?;
        file(&app, &p.code, &size)
    };
    let data = off_thread(move || std::fs::read(path))
        .await?
        .map_err(|_| missing("Photo"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            // The owner can delete a photo, so nothing in between may keep a copy.
            (header::CACHE_CONTROL, "private, no-cache"),
        ],
        data,
    ))
}

pub async fn mine(State(app): State<Arc<App>>, u: User) -> Res<Json<Value>> {
    let list = app
        .db()
        .prepare(
            "SELECT p.code, p.status, p.amount, d.unit, p.done_on, d.title, g.name, p.review_note, p.has_photo, d.id,
               coalesce(t.name, p.person_name), p.claimed, t.id IS NULL, p.person_name,
               1 + (SELECT count(*) FROM team WHERE proof_id = p.id),
               (SELECT n.code FROM proofs n WHERE n.code = p.next_code)
             FROM proofs p JOIN drives d ON d.id = p.drive_id JOIN groups g ON g.id = d.group_id
             LEFT JOIN team t ON t.proof_id = p.id AND t.user_id = ?1
             WHERE p.user_id = ?1 OR t.id IS NOT NULL ORDER BY p.sent_at DESC, p.id DESC",
        )?
        .query_map([u.id], |r| {
            Ok(json!({
                "code": r.get::<_, String>(0)?, "status": r.get::<_, String>(1)?, "amount": r.get::<_, f64>(2)?,
                "unit": r.get::<_, String>(3)?, "done_on": r.get::<_, String>(4)?, "drive": r.get::<_, String>(5)?,
                "group": r.get::<_, String>(6)?, "review_note": r.get::<_, String>(7)?,
                "has_photo": r.get::<_, bool>(8)?, "drive_id": r.get::<_, i64>(9)?, "name": r.get::<_, Option<String>>(10)?,
                "claimed": r.get::<_, Option<f64>>(11)?, "sender": r.get::<_, bool>(12)?,
                "sent_by": r.get::<_, Option<String>>(13)?, "people": r.get::<_, i64>(14)?,
                "next": r.get::<_, Option<String>>(15)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(list.into()))
}

struct Seen {
    id: i64,
    code: String,
    name: Option<String>,
    sha: String,
    before: Option<String>,
    look: Option<u64>,
    drive: String,
}

/// Proofs waiting for this organiser, oldest first, with anything worth a second look.
pub async fn queue(State(app): State<Arc<App>>, u: User) -> Res<Json<Value>> {
    let db = app.db();
    let mut out = Vec::new();
    let mut seen: HashMap<i64, Vec<Seen>> = HashMap::new();
    let mut q = db.prepare(
        "SELECT p.id, p.code, p.person_name, p.amount, d.unit, p.note, p.done_on, p.taken_on, p.sent_at,
           d.title, g.name, g.id, p.photo_sha, p.look, p.user_id,
           d.id, p.before_look
         FROM proofs p JOIN drives d ON d.id = p.drive_id JOIN groups g ON g.id = d.group_id
         JOIN members m ON m.group_id = g.id AND m.user_id = ?1 AND m.role = 'organiser'
         WHERE p.status = 'pending' ORDER BY p.sent_at, p.id",
    )?;
    let mut rows = q.query([u.id])?;
    while let Some(r) = rows.next()? {
        let (id, group): (i64, i64) = (r.get(0)?, r.get(11)?);
        let (done, taken): (String, Option<String>) = (r.get(6)?, r.get(7)?);
        let (sha, look): (String, String) = (r.get(12)?, r.get(13)?);
        let mut notes = Vec::new();
        if let (Some(t), Some(d)) = (&taken, parse_date(&done))
            && let Some(t2) = parse_date(t)
            && (t2 - d).whole_days().abs() > 1
        {
            notes.push(json!({ "kind": "date", "taken_on": t }));
        }
        // Only this group's own proofs are compared, so nothing leaks between groups.
        if let Entry::Vacant(slot) = seen.entry(group) {
            let all = db
                .prepare(
                    "SELECT p.id, p.code, p.person_name, p.photo_sha, p.look, d.title, p.before_sha
                     FROM proofs p JOIN drives d ON d.id = p.drive_id
                     WHERE d.group_id = ? AND p.status <> 'rejected'",
                )?
                .query_map([group], |x| {
                    Ok(Seen {
                        id: x.get(0)?,
                        code: x.get(1)?,
                        name: x.get(2)?,
                        sha: x.get(3)?,
                        look: u64::from_str_radix(&x.get::<_, String>(4)?, 16).ok(),
                        drive: x.get(5)?,
                        before: x.get(6)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            slot.insert(all);
        }
        let look = u64::from_str_radix(&look, 16).ok();
        let before: Option<String> = r.get(16)?;
        let before_look = before.as_ref().and_then(|b| u64::from_str_radix(b, 16).ok());
        if look
            .zip(before_look)
            .is_some_and(|(a, b)| photo::looks_alike(a, b))
        {
            notes.push(json!({ "kind": "unchanged" }));
        }
        let (mut twice, mut close) = (Vec::new(), Vec::new());
        for x in seen[&group].iter().filter(|x| x.id != id) {
            // The fingerprint outlives a deleted photo, so the file can't be used twice.
            let same = x.sha == sha || x.before.as_ref() == Some(&sha);
            let alike = look.zip(x.look).is_some_and(|(a, b)| photo::looks_alike(a, b));
            if same || alike {
                (if same { &mut twice } else { &mut close }).push(json!({
                    "kind": if same { "same" } else { "alike" },
                    "code": x.code, "name": x.name, "drive": x.drive,
                }));
            }
        }
        // The strongest signs come first and are never the ones left out.
        notes.extend(twice.into_iter().chain(close).take(6));
        let mates = team::list(&db, id, Some(&u), true)?;
        let yours = r.get::<_, Option<i64>>(14)? == Some(u.id) || mates.iter().any(|m| m["you"] == true);
        out.push(json!({
            "code": r.get::<_, String>(1)?, "name": r.get::<_, Option<String>>(2)?, "amount": r.get::<_, f64>(3)?,
            "unit": r.get::<_, String>(4)?, "note": r.get::<_, String>(5)?, "done_on": done, "taken_on": taken,
            "sent_at": r.get::<_, String>(8)?, "drive": r.get::<_, String>(9)?, "group": r.get::<_, String>(10)?,
            "drive_id": r.get::<_, i64>(15)?, "has_before": before.is_some(),
            "yours": yours, "look_at": notes,
            "team": mates.iter().map(|m| json!({ "id": m["id"], "name": m["name"], "email": m["email"] })).collect::<Vec<_>>(),
        }));
    }
    Ok(Json(out.into()))
}

#[derive(Deserialize)]
pub struct Verdict {
    #[serde(default)]
    pub note: String,
    pub amount: Option<f64>,
    /// The team as the organiser saw it. Approving covers nobody else.
    #[serde(default)]
    pub team: Vec<i64>,
}

/// Approves, rejects or revokes. Approving and revoking also write to the record,
/// in the same transaction.
pub fn decide(app: &App, u: &User, code: &str, verdict: &str, q: Verdict) -> Res<()> {
    let note = long_text(
        "The reason",
        &q.note,
        if verdict == "approve" { 0 } else { 3 },
        300,
    )?;
    let mut db = app.db();
    let tx = db.transaction()?;
    let p = find(&tx, code)?;
    if role(&tx, p.group, Some(u))?.as_deref() != Some("organiser") {
        return Err(missing("Proof"));
    }
    if verdict != "revoke" && (p.user == Some(u.id) || team::has(&tx, p.id, u.id)?) {
        return Err(denied("You can't check your own proof. Ask another organiser."));
    }
    let (from, to) = match verdict {
        "approve" => ("pending", "approved"),
        "reject" => ("pending", "rejected"),
        _ => ("approved", "revoked"),
    };
    if p.status != from {
        return Err(conflict(format!("This proof is already {}.", p.status)));
    }
    if verdict == "approve" && team::ids(&tx, p.id)? != q.team {
        return Err(conflict(
            "The people on this proof changed while you were looking. Check the names and approve it again.",
        ));
    }
    if let (Some(a), "approve") = (q.amount, verdict) {
        let a = amount(a)?;
        let sent: f64 = tx.query_row("SELECT amount FROM proofs WHERE id = ?", [p.id], |r| r.get(0))?;
        if a != sent {
            if note.chars().count() < 3 {
                return Err(bad("Say why you changed the amount, so the member knows."));
            }
            tx.execute(
                "UPDATE proofs SET amount = ?, claimed = ? WHERE id = ?",
                params![a, sent, p.id],
            )?;
        }
    }
    tx.execute(
        "UPDATE proofs SET status = ?, review_note = ?, reviewer_id = ?, reviewed_at = ? WHERE id = ?",
        params![to, note, u.id, now(), p.id],
    )?;
    if verdict == "approve" {
        let (mut facts, before) = tx.query_row(
            "SELECT g.name, d.title, p.amount, d.unit, p.done_on, p.photo_sha, p.copy_sha, p.person_salt, p.person_name,
               p.before_sha, p.before_copy
             FROM proofs p JOIN drives d ON d.id = p.drive_id JOIN groups g ON g.id = d.group_id WHERE p.id = ?",
            [p.id],
            |r| {
                let facts = json!({
                    "group": r.get::<_, String>(0)?, "drive": r.get::<_, String>(1)?,
                    "amount": r.get::<_, f64>(2)?, "unit": r.get::<_, String>(3)?, "done_on": r.get::<_, String>(4)?,
                    "photo": r.get::<_, String>(5)?, "copy": r.get::<_, String>(6)?,
                    "person": record::person(&r.get::<_, String>(7)?, &r.get::<_, String>(8)?),
                });
                let before = r.get::<_, Option<String>>(9)?.zip(r.get::<_, Option<String>>(10)?);
                Ok((facts, before))
            },
        )?;
        if let Some((sha, copy)) = before {
            facts["before"] = json!(sha);
            facts["before_copy"] = json!(copy);
        }
        let mates = team::hashes(&tx, p.id)?;
        if !mates.is_empty() {
            facts["team"] = json!(mates);
        }
        record::append(&tx, "approve", &p.code, facts)?;
    } else if verdict == "revoke" {
        record::append(&tx, "revoke", &p.code, json!({}))?;
    }
    tx.commit()?;
    Ok(())
}

/// Emails everyone on a proof what was decided, if they asked for that.
fn tell_team(app: &App, code: &str) -> Res<()> {
    let found = app
        .db()
        .prepare(
            "SELECT u.email, p.status, p.amount, d.unit, d.title, p.review_note, p.code, d.id, p.claimed, u.id = p.user_id
             FROM proofs p JOIN drives d ON d.id = p.drive_id
             JOIN users u ON u.id = p.user_id OR u.id IN (SELECT user_id FROM team WHERE proof_id = p.id)
             WHERE p.code = ? AND u.notify = 1",
        )?
        .query_map(
            [tidy_code(code)],
            |r| {
                let what = format!(
                    "{} {} for {}",
                    r.get::<_, f64>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?
                );
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    what,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, Option<f64>>(8)?,
                    r.get::<_, Option<bool>>(9)? == Some(true),
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let url = &app.set.url;
    for (to, status, what, why, code, drive, claimed, sender) in found {
        let changed = claimed
            .map(|c| format!("You sent {c}. The organiser changed the amount and wrote: {why}\n\n"))
            .unwrap_or_default();
        let (subject, text) = match status.as_str() {
            "approved" => (
                "Your proof is approved",
                format!(
                    "An organiser approved your proof: {what}.\n\n{changed}See it, share it or print the certificate:\n{url}/p/{code}\n"
                ),
            ),
            "rejected" => (
                "Your proof needs another look",
                format!(
                    "An organiser didn't approve your proof: {what}.\n\nTheir reason: {why}\n\n{}\n",
                    if sender {
                        format!("Send it again:\n{url}/d/{drive}/send?again={code}")
                    } else {
                        format!("{url}/p/{code}")
                    }
                ),
            ),
            _ => (
                "An approval was withdrawn",
                format!(
                    "An organiser withdrew the approval of your proof: {what}.\n\nTheir reason: {why}\n\n{url}/p/{code}\n"
                ),
            ),
        };
        app.post(to, subject, text + &goodbye(url));
    }
    Ok(())
}

fn goodbye(url: &str) -> String {
    format!("\nTurn these emails off: {url}/account\n")
}

/// Emails organisers when proof starts waiting: once per pile, not once per proof.
fn tell_organisers(app: &App, code: &str) -> Res<()> {
    let list = app
        .db()
        .prepare(
            "SELECT u.email, g.name FROM proofs p JOIN drives d ON d.id = p.drive_id JOIN groups g ON g.id = d.group_id
             JOIN members m ON m.group_id = g.id AND m.role = 'organiser' JOIN users u ON u.id = m.user_id
             WHERE p.code = ? AND u.notify = 1 AND u.id IS NOT p.user_id
               AND 1 = (SELECT count(*) FROM proofs o JOIN drives e ON e.id = o.drive_id
                        WHERE e.group_id = g.id AND o.status = 'pending' AND o.user_id IS NOT u.id)",
        )?
        .query_map([code], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    let url = &app.set.url;
    for (to, group) in list {
        let text = format!(
            "Someone sent new proof to {group}. Check it here:\n{url}/review\n\nYou won't get another email about this group until you've cleared the list.\n"
        );
        app.post(to, "Proof is waiting for you", text + &goodbye(url));
    }
    Ok(())
}

pub async fn verdict(
    State(app): State<Arc<App>>,
    u: User,
    Path((code, verdict)): Path<(String, String)>,
    Json(q): Json<Verdict>,
) -> Res<Json<Value>> {
    if !["approve", "reject", "revoke"].contains(&verdict.as_str()) {
        return Err(missing("Page"));
    }
    decide(&app, &u, &code, &verdict, q)?;
    tell_team(&app, &code)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Withdraw {
    /// The status that was on the person's screen.
    seen: Option<String>,
}

/// The owner takes a proof back. Before approval it simply goes; after, the
/// photo and name go and the counted amount stays.
pub async fn withdraw(
    State(app): State<Arc<App>>,
    u: User,
    Path(code): Path<String>,
    Query(q): Query<Withdraw>,
) -> Res<Json<Value>> {
    let db = app.db();
    let p = find(&db, &code)?;
    if p.user != Some(u.id) {
        return Err(missing("Proof"));
    }
    if q.seen.is_some_and(|s| s != p.status) {
        return Err(conflict(
            "An organiser checked this proof while you had it open. Look at it again before you delete anything.",
        ));
    }
    if matches!(p.status.as_str(), "pending" | "rejected") {
        db.execute("DELETE FROM proofs WHERE id = ?", [p.id])?;
    } else {
        forget(&db, "id = ?", p.id)?;
    }
    crate::db::scrub(&db);
    remove_files(&app, &p.code);
    Ok(Json(json!({ "status": p.status })))
}

#[derive(Deserialize)]
pub struct Visibility {
    is_public: bool,
}

pub async fn set_public(
    State(app): State<Arc<App>>,
    u: User,
    Path(code): Path<String>,
    Json(q): Json<Visibility>,
) -> Res<Json<Value>> {
    let n = app.db().execute(
        "UPDATE proofs SET is_public = ? WHERE code = ? AND user_id = ? AND has_photo = 1",
        params![q.is_public, tidy_code(&code), u.id],
    )?;
    if n == 0 {
        Err(missing("Proof"))
    } else {
        Ok(Json(json!({ "ok": true })))
    }
}

/// The part of the record that a proof's page checks: its own entry and up to
/// 200 after it, so the page stays light however long the record gets.
pub async fn entries(
    State(app): State<Arc<App>>,
    Visitor(v): Visitor,
    Path(code): Path<String>,
) -> Res<Json<Value>> {
    let db = app.db();
    let p = visible(&db, &code, v.as_ref())?;
    let about = record::about(&db, &record::reference(&p.code))?;
    let near = match about.first() {
        Some(e) => record::from(&db, e.seq, 201)?,
        None => Vec::new(),
    };
    Ok(Json(
        json!({ "about": about, "entries": near, "total": record::head(&db)?.0 }),
    ))
}

/// For whoever runs the site: takes down one proof's photos, with every name on it.
/// If it wasn't approved, the whole proof goes.
pub fn take_down(app: &App, code: &str) -> Res<()> {
    let db = app.db();
    let p = find(&db, code)?;
    if matches!(p.status.as_str(), "pending" | "rejected") {
        db.execute("DELETE FROM proofs WHERE id = ?", [p.id])?;
    } else {
        forget(&db, "id = ?", p.id)?;
        db.execute(
            "UPDATE team SET name = NULL, salt = NULL, user_id = NULL WHERE proof_id = ?",
            [p.id],
        )?;
    }
    crate::db::scrub(&db);
    remove_files(app, &p.code);
    Ok(())
}

pub async fn public_record(State(app): State<Arc<App>>) -> Res<Json<Value>> {
    let db = app.db();
    let anchors = db
        .prepare("SELECT seq, hash, network, digest, at FROM anchors ORDER BY seq")?
        .query_map([], |r| {
            Ok(json!({
                "seq": r.get::<_, i64>(0)?, "hash": r.get::<_, String>(1)?, "network": r.get::<_, String>(2)?,
                "digest": r.get::<_, String>(3)?, "at": r.get::<_, String>(4)?,
            }))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Json(json!({ "entries": record::all(&db)?, "anchors": anchors })))
}
