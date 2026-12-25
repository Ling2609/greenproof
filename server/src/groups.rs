use crate::{
    App,
    auth::{User, Visitor},
    error::{Res, bad, conflict, denied, missing},
    util::{amount, code, long_text, now, parse_date, text, tidy_code},
};
use axum::{
    Json,
    extract::{Path, State},
    http::header,
    response::IntoResponse,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

pub fn role(c: &Connection, group: i64, user: Option<&User>) -> rusqlite::Result<Option<String>> {
    let Some(u) = user else { return Ok(None) };
    c.query_row(
        "SELECT role FROM members WHERE group_id = ? AND user_id = ?",
        [group, u.id],
        |r| r.get(0),
    )
    .optional()
}

/// The group's id, if this person organises it.
fn organised(c: &Connection, slug: &str, u: &User) -> Res<i64> {
    let id = find(c, slug)?;
    if role(c, id, Some(u))?.as_deref() != Some("organiser") {
        return Err(denied("Only organisers of this group can do that."));
    }
    Ok(id)
}

fn find(c: &Connection, slug: &str) -> Res<i64> {
    c.query_row("SELECT id FROM groups WHERE slug = ?", [slug], |r| r.get(0))
        .optional()?
        .ok_or_else(|| missing("Group"))
}

fn slug_for(c: &Connection, name: &str) -> rusqlite::Result<String> {
    let mut base = String::new();
    for ch in name.to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch);
        } else if !base.is_empty() && !base.ends_with('-') {
            base.push('-');
        }
    }
    let base: String = base.chars().take(40).collect();
    let base = match base.trim_matches('-') {
        "" => "group",
        b => b,
    };
    let mut slug = base.to_string();
    let mut n = 2;
    while c
        .prepare("SELECT 1 FROM groups WHERE slug = ?")?
        .exists([&slug])?
    {
        slug = format!("{base}-{n}");
        n += 1;
    }
    Ok(slug)
}

#[derive(Deserialize)]
pub struct GroupForm {
    name: String,
    about: String,
}

pub async fn create(State(app): State<Arc<App>>, u: User, Json(q): Json<GroupForm>) -> Res<Json<Value>> {
    app.limit(format!("group {}", u.id), 10, 60)?;
    let name = text("The group's name", &q.name, 2, 80)?;
    let about = long_text("The description", &q.about, 0, 600)?;
    let mut db = app.db();
    if app.set.invite_only
        && db.prepare("SELECT 1 FROM groups")?.exists([])?
        && !db
            .prepare("SELECT 1 FROM members WHERE user_id = ? AND role = 'organiser'")?
            .exists([u.id])?
    {
        return Err(denied("On this site only organisers can start new groups."));
    }
    let tx = db.transaction()?;
    let slug = slug_for(&tx, &name)?;
    tx.execute(
        "INSERT INTO groups (slug, name, about, join_code, created_at) VALUES (?,?,?,?,?)",
        params![slug, name, about, code(10), now()],
    )?;
    tx.execute(
        "INSERT INTO members VALUES (?,?,'organiser')",
        [tx.last_insert_rowid(), u.id],
    )?;
    tx.commit()?;
    Ok(Json(json!({ "slug": slug })))
}

pub async fn edit(
    State(app): State<Arc<App>>,
    u: User,
    Path(slug): Path<String>,
    Json(q): Json<GroupForm>,
) -> Res<Json<Value>> {
    let db = app.db();
    let id = organised(&db, &slug, &u)?;
    db.execute(
        "UPDATE groups SET name = ?, about = ? WHERE id = ?",
        params![
            text("The group's name", &q.name, 2, 80)?,
            long_text("The description", &q.about, 0, 600)?,
            id
        ],
    )?;
    Ok(Json(json!({ "ok": true })))
}

const DRIVE: &str = "SELECT d.id, d.title, d.about, d.unit, d.goal, d.starts_on, d.ends_on,
  coalesce((SELECT sum(amount) FROM proofs WHERE drive_id = d.id AND status = 'approved'), 0),
  (SELECT count(*) FROM proofs WHERE drive_id = d.id AND status = 'approved'),
  (SELECT count(*) FROM (
    SELECT coalesce(user_id, 'proof ' || id) FROM proofs WHERE drive_id = d.id AND status = 'approved'
    UNION SELECT coalesce(t.user_id, 'team ' || t.id) FROM team t JOIN proofs p ON p.id = t.proof_id
      WHERE p.drive_id = d.id AND p.status = 'approved'))
  FROM drives d";

fn drive_json(r: &Row) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "about": r.get::<_, String>(2)?,
        "unit": r.get::<_, String>(3)?, "goal": r.get::<_, Option<f64>>(4)?,
        "starts_on": r.get::<_, String>(5)?, "ends_on": r.get::<_, String>(6)?,
        "total": r.get::<_, f64>(7)?, "proofs": r.get::<_, i64>(8)?, "people": r.get::<_, i64>(9)?,
    }))
}

/// Approved proofs whose owner agreed to show them on the group's page.
fn wall(c: &Connection, which: &str, id: i64) -> rusqlite::Result<Vec<Value>> {
    c.prepare(&format!(
        "SELECT p.code, p.person_name, p.amount, d.unit, p.done_on, d.title,
           (SELECT count(*) FROM team WHERE proof_id = p.id)
         FROM proofs p JOIN drives d ON d.id = p.drive_id
         WHERE {which} = ? AND p.status = 'approved' AND p.is_public = 1 AND p.has_photo = 1
         ORDER BY p.reviewed_at DESC, p.id DESC LIMIT 60"
    ))?
    .query_map([id], |r| {
        Ok(json!({
            "code": r.get::<_, String>(0)?, "name": r.get::<_, Option<String>>(1)?,
            "amount": r.get::<_, f64>(2)?, "unit": r.get::<_, String>(3)?,
            "done_on": r.get::<_, String>(4)?, "drive": r.get::<_, String>(5)?,
            // Only the person who sent it chose to be shown here, so the others are just counted.
            "others": r.get::<_, i64>(6)?,
        }))
    })?
    .collect()
}

pub async fn show(
    State(app): State<Arc<App>>,
    Visitor(v): Visitor,
    Path(slug): Path<String>,
) -> Res<Json<Value>> {
    let db = app.db();
    let id = find(&db, &slug)?;
    let role = role(&db, id, v.as_ref())?;
    let (name, about, join): (String, String, String) = db.query_row(
        "SELECT name, about, join_code FROM groups WHERE id = ?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let drives = db
        .prepare(&format!(
            "{DRIVE} WHERE d.group_id = ? ORDER BY d.ends_on DESC, d.id DESC"
        ))?
        .query_map([id], drive_json)?
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = json!({
        "slug": slug, "name": name, "about": about, "role": role,
        "drives": drives, "wall": wall(&db, "d.group_id", id)?,
    });
    if role.as_deref() == Some("organiser") {
        out["join_code"] = json!(join);
        out["members"] = db
            .prepare(
                "SELECT u.id, u.name, u.email, m.role FROM members m JOIN users u ON u.id = m.user_id
                 WHERE m.group_id = ? ORDER BY m.role DESC, u.name",
            )?
            .query_map([id], |r| {
                let uid: i64 = r.get(0)?;
                Ok(json!({
                    "id": uid, "name": r.get::<_, String>(1)?, "email": r.get::<_, String>(2)?,
                    "role": r.get::<_, String>(3)?, "you": Some(uid) == v.as_ref().map(|u| u.id),
                }))
            })?
            .collect::<Result<Vec<_>, _>>()?
            .into();
    }
    Ok(Json(out))
}

pub async fn new_join_code(
    State(app): State<Arc<App>>,
    u: User,
    Path(slug): Path<String>,
) -> Res<Json<Value>> {
    let db = app.db();
    let id = organised(&db, &slug, &u)?;
    let c = code(10);
    db.execute("UPDATE groups SET join_code = ? WHERE id = ?", params![c, id])?;
    Ok(Json(json!({ "join_code": c })))
}

pub fn invited(c: &Connection, code: &str) -> Res<(i64, String, String)> {
    c.query_row(
        "SELECT id, slug, name FROM groups WHERE join_code = ?",
        [tidy_code(code)],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()?
    .ok_or_else(|| bad("This invite link no longer works. Ask an organiser for the current one."))
}

pub async fn invite(State(app): State<Arc<App>>, Path(code): Path<String>) -> Res<Json<Value>> {
    let (_, slug, name) = invited(&app.db(), &code)?;
    Ok(Json(json!({ "slug": slug, "name": name })))
}

pub async fn join(State(app): State<Arc<App>>, u: User, Path(code): Path<String>) -> Res<Json<Value>> {
    app.limit(format!("join {}", u.id), 30, 60)?;
    let db = app.db();
    let (id, slug, _) = invited(&db, &code)?;
    db.execute("INSERT OR IGNORE INTO members VALUES (?,?,'member')", [id, u.id])?;
    Ok(Json(json!({ "slug": slug })))
}

/// Stops a group from ending up with nobody in charge.
fn keep_one_organiser(c: &Connection, group: i64, leaving: i64) -> Res<()> {
    let others: i64 = c.query_row(
        "SELECT count(*) FROM members WHERE group_id = ? AND role = 'organiser' AND user_id <> ?",
        [group, leaving],
        |r| r.get(0),
    )?;
    if others == 0 {
        return Err(conflict(
            "A group needs at least one organiser. Make someone else an organiser first.",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct RoleForm {
    role: String,
}

pub async fn set_role(
    State(app): State<Arc<App>>,
    u: User,
    Path((slug, who)): Path<(String, i64)>,
    Json(q): Json<RoleForm>,
) -> Res<Json<Value>> {
    let db = app.db();
    let id = organised(&db, &slug, &u)?;
    match q.role.as_str() {
        "member" => keep_one_organiser(&db, id, who)?,
        "organiser" => {}
        _ => return Err(bad("Pick organiser or member.")),
    }
    let n = db.execute(
        "UPDATE members SET role = ? WHERE group_id = ? AND user_id = ?",
        params![q.role, id, who],
    )?;
    if n == 0 {
        Err(missing("Member"))
    } else {
        Ok(Json(json!({ "ok": true })))
    }
}

pub async fn remove_member(
    State(app): State<Arc<App>>,
    u: User,
    Path((slug, who)): Path<(String, i64)>,
) -> Res<Json<Value>> {
    let db = app.db();
    let id = organised(&db, &slug, &u)?;
    keep_one_organiser(&db, id, who)?;
    db.execute(
        "DELETE FROM members WHERE group_id = ? AND user_id = ?",
        [id, who],
    )?;
    crate::team::leave(&db, id, who)?;
    Ok(Json(json!({ "ok": true })))
}

pub async fn leave(State(app): State<Arc<App>>, u: User, Path(slug): Path<String>) -> Res<Json<Value>> {
    let db = app.db();
    let id = find(&db, &slug)?;
    if role(&db, id, Some(&u))?.as_deref() == Some("organiser") {
        keep_one_organiser(&db, id, u.id)?;
    }
    db.execute(
        "DELETE FROM members WHERE group_id = ? AND user_id = ?",
        [id, u.id],
    )?;
    crate::team::leave(&db, id, u.id)?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct DriveForm {
    title: String,
    about: String,
    unit: String,
    goal: Option<f64>,
    starts_on: String,
    ends_on: String,
}

impl DriveForm {
    fn check(self) -> Res<Self> {
        let (Some(a), Some(b)) = (parse_date(&self.starts_on), parse_date(&self.ends_on)) else {
            return Err(bad("Pick a start date and an end date."));
        };
        if b < a {
            return Err(bad("The drive ends before it starts. Check the dates."));
        }
        Ok(DriveForm {
            title: text("The drive's name", &self.title, 2, 100)?,
            about: long_text("The description", &self.about, 0, 1000)?,
            unit: text("What you are counting", &self.unit, 1, 30)?,
            goal: self.goal.map(amount).transpose()?,
            ..self
        })
    }
}

pub async fn create_drive(
    State(app): State<Arc<App>>,
    u: User,
    Path(slug): Path<String>,
    Json(q): Json<DriveForm>,
) -> Res<Json<Value>> {
    let q = q.check()?;
    let db = app.db();
    let id = organised(&db, &slug, &u)?;
    db.execute(
        "INSERT INTO drives (group_id, title, about, unit, goal, starts_on, ends_on, created_at)
         VALUES (?,?,?,?,?,?,?,?)",
        params![
            id,
            q.title,
            q.about,
            q.unit,
            q.goal,
            q.starts_on,
            q.ends_on,
            now()
        ],
    )?;
    Ok(Json(json!({ "id": db.last_insert_rowid() })))
}

pub async fn edit_drive(
    State(app): State<Arc<App>>,
    u: User,
    Path(id): Path<i64>,
    Json(q): Json<DriveForm>,
) -> Res<Json<Value>> {
    let q = q.check()?;
    let db = app.db();
    let (group, unit, sent): (i64, String, i64) = db
        .query_row(
            "SELECT group_id, unit, (SELECT count(*) FROM proofs WHERE drive_id = drives.id) FROM drives WHERE id = ?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| missing("Drive"))?;
    if role(&db, group, Some(&u))?.as_deref() != Some("organiser") {
        return Err(denied("Only organisers of this group can do that."));
    }
    if unit != q.unit && sent > 0 {
        return Err(conflict(format!(
            "People have already sent proof in {unit}, so what you count can't change. Start a new drive instead."
        )));
    }
    db.execute(
        "UPDATE drives SET title=?, about=?, unit=?, goal=?, starts_on=?, ends_on=? WHERE id=?",
        params![q.title, q.about, q.unit, q.goal, q.starts_on, q.ends_on, id],
    )?;
    Ok(Json(json!({ "ok": true })))
}

/// Removes a drive nobody has been approved for. Once there are certificates, it stays.
pub async fn remove_drive(State(app): State<Arc<App>>, u: User, Path(id): Path<i64>) -> Res<Json<Value>> {
    let codes = {
        let db = app.db();
        let group: i64 = db
            .query_row("SELECT group_id FROM drives WHERE id = ?", [id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| missing("Drive"))?;
        if role(&db, group, Some(&u))?.as_deref() != Some("organiser") {
            return Err(denied("Only organisers of this group can do that."));
        }
        if db
            .prepare("SELECT 1 FROM proofs WHERE drive_id = ? AND status IN ('approved','revoked')")?
            .exists([id])?
        {
            return Err(conflict(
                "This drive has proof that was approved or withdrawn, so it can't be deleted. Change its last day to close it.",
            ));
        }
        let codes = codes(&db, "drive_id = ?", id)?;
        db.execute("DELETE FROM drives WHERE id = ?", [id])?;
        codes
    };
    codes.iter().for_each(|c| crate::proofs::remove_files(&app, c));
    Ok(Json(json!({ "ok": true })))
}

fn codes(c: &Connection, which: &str, id: i64) -> rusqlite::Result<Vec<String>> {
    c.prepare(&format!("SELECT code FROM proofs WHERE {which}"))?
        .query_map([id], |r| r.get(0))?
        .collect()
}

#[derive(Deserialize)]
pub struct Removal {
    name: String,
}

pub async fn remove(
    State(app): State<Arc<App>>,
    u: User,
    Path(slug): Path<String>,
    Json(q): Json<Removal>,
) -> Res<Json<Value>> {
    {
        let db = app.db();
        let id = organised(&db, &slug, &u)?;
        let name: String = db.query_row("SELECT name FROM groups WHERE id = ?", [id], |r| r.get(0))?;
        let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        if plain(&q.name) != plain(&name) {
            return Err(bad(format!("Type the group's name exactly: {name}")));
        }
    }
    erase(&app, &slug)?;
    Ok(Json(json!({ "ok": true })))
}

/// Deletes a group with its drives, proofs and photos. Its entries in the
/// record stay, because the record is append-only.
pub fn erase(app: &App, slug: &str) -> Res<()> {
    let codes = {
        let db = app.db();
        let id = find(&db, slug)?;
        let codes = codes(&db, "drive_id IN (SELECT id FROM drives WHERE group_id = ?)", id)?;
        db.execute("DELETE FROM groups WHERE id = ?", [id])?;
        crate::db::scrub(&db);
        codes
    };
    codes.iter().for_each(|c| crate::proofs::remove_files(app, c));
    Ok(())
}

/// Everything that was checked, newest first, so organisers can find any of it
/// again. Most proof isn't on the public page.
fn checked(c: &Connection, drive: i64) -> rusqlite::Result<Vec<Value>> {
    c.prepare(
        "SELECT p.code, p.person_name, p.amount, p.status, p.done_on, (SELECT count(*) FROM team WHERE proof_id = p.id)
         FROM proofs p WHERE p.drive_id = ? AND p.status <> 'pending' ORDER BY p.reviewed_at DESC, p.id DESC",
    )?
    .query_map([drive], |r| {
        Ok(json!({
            "code": r.get::<_, String>(0)?, "name": r.get::<_, Option<String>>(1)?, "amount": r.get::<_, f64>(2)?,
            "status": r.get::<_, String>(3)?, "done_on": r.get::<_, String>(4)?, "others": r.get::<_, i64>(5)?,
        }))
    })?
    .collect()
}

/// Who did how much, biggest first. Proof whose owner took their name off it is
/// added up in one line without a name, even if their account still exists.
/// A team's amount is shared out equally, so the list adds up to the total.
fn by_person(c: &Connection, drive: i64) -> rusqlite::Result<Vec<Value>> {
    c.prepare(
        "WITH done AS (
           SELECT id, user_id, person_name,
             amount / (1 + (SELECT count(*) FROM team WHERE proof_id = proofs.id)) AS share
           FROM proofs WHERE drive_id = ? AND status = 'approved'),
         parts AS (
           SELECT id, share, iif(person_name IS NULL, NULL, user_id) AS who FROM done
           UNION ALL SELECT done.id, share, team.user_id FROM team JOIN done ON done.id = team.proof_id)
         SELECT u.name, sum(share), count(DISTINCT parts.id), u.email FROM parts LEFT JOIN users u ON u.id = who
         GROUP BY u.id ORDER BY u.id IS NULL, 2 DESC, u.name",
    )?
    .query_map([drive], |r| {
        Ok(json!({
            "name": r.get::<_, Option<String>>(0)?, "amount": r.get::<_, f64>(1)?, "proofs": r.get::<_, i64>(2)?,
            "email": r.get::<_, Option<String>>(3)?,
        }))
    })?
    .collect()
}

pub async fn show_drive(
    State(app): State<Arc<App>>,
    Visitor(v): Visitor,
    Path(id): Path<i64>,
) -> Res<Json<Value>> {
    let db = app.db();
    let mut d = db
        .query_row(&format!("{DRIVE} WHERE d.id = ?"), [id], drive_json)
        .optional()?
        .ok_or_else(|| missing("Drive"))?;
    let (gid, slug, name, join): (i64, String, String, String) = db.query_row(
        "SELECT g.id, g.slug, g.name, g.join_code FROM groups g JOIN drives d ON d.group_id = g.id WHERE d.id = ?",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    d["group"] = json!({ "slug": slug, "name": name });
    let role = role(&db, gid, v.as_ref())?;
    if role.as_deref() == Some("organiser") {
        d["join_code"] = json!(join);
        d["by_person"] = by_person(&db, id)?.into();
        let checked = checked(&db, id)?;
        d["can_delete"] = json!(checked.iter().all(|p| p["status"] == "rejected"));
        d["checked"] = checked.into();
    }
    d["role"] = json!(role);
    d["wall"] = wall(&db, "d.id", id)?.into();
    Ok(Json(d))
}

/// Spreadsheet programs run cells that start with these as formulas.
fn cell(s: &str) -> String {
    let risky = s.starts_with(['=', '+', '-', '@', '\t', '\r']);
    format!("\"{}{}\"", if risky { "'" } else { "" }, s.replace('"', "\"\""))
}

pub async fn export(
    State(app): State<Arc<App>>,
    u: User,
    Path(slug): Path<String>,
) -> Res<impl IntoResponse> {
    let db = app.db();
    let id = organised(&db, &slug, &u)?;
    let mut csv = String::from(
        "\u{feff}Code,Drive,Name,Amount,Unit,Done on,Status,Sent (UTC),Checked (UTC),Checked by,Note,Amount sent,Team,Email\r\n",
    );
    let mut q = db.prepare(
        "SELECT p.code, d.title, coalesce(p.person_name, ''), p.amount, d.unit, p.done_on, p.status,
           p.sent_at, coalesce(p.reviewed_at, ''), coalesce(r.name, ''), p.note,
           coalesce(p.claimed, p.amount),
           coalesce((SELECT group_concat(name, '; ') FROM team WHERE proof_id = p.id), ''),
           iif(p.person_name IS NULL, '', coalesce(s.email, ''))
         FROM proofs p JOIN drives d ON d.id = p.drive_id LEFT JOIN users r ON r.id = p.reviewer_id
           LEFT JOIN users s ON s.id = p.user_id
         WHERE d.group_id = ? ORDER BY p.sent_at",
    )?;
    let mut rows = q.query([id])?;
    while let Some(r) = rows.next()? {
        let mut line = Vec::new();
        for i in 0..14 {
            line.push(if i == 3 || i == 11 {
                r.get::<_, f64>(i)?.to_string()
            } else {
                cell(&r.get::<_, String>(i)?)
            });
        }
        csv += &line.join(",");
        csv += "\r\n";
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{slug}-proofs.csv\""),
            ),
        ],
        csv,
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn csv_cells_are_not_formulas() {
        assert_eq!(super::cell("=1+1"), "\"'=1+1\"");
        assert_eq!(super::cell("say \"hi\""), "\"say \"\"hi\"\"\"");
    }
}
