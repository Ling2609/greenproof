use crate::{
    App,
    error::{Fail, Res, bad, broken, conflict, denied},
    off_thread,
    util::{in_seconds, now, sha256, text, token},
};
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    extract::{ConnectInfo, FromRequestParts, State},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{AppendHeaders, IntoResponse},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    net::{Ipv6Addr, SocketAddr},
    sync::Arc,
};

const COOKIE: &str = "greenproof";
const MONTH: i64 = 30 * 24 * 3600;

type SetCookie = AppendHeaders<[(header::HeaderName, String); 1]>;

#[derive(Clone, Debug)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: String,
}

/// The visitor, signed in or not.
pub struct Visitor(pub Option<User>);

fn cookie(h: &HeaderMap) -> Option<&str> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|p| p.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

impl FromRequestParts<Arc<App>> for Visitor {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, app: &Arc<App>) -> Res<Self> {
        let Some(t) = cookie(&p.headers) else {
            return Ok(Visitor(None));
        };
        Ok(Visitor(
            app.db()
                .query_row(
                    "SELECT u.id, u.name, u.email FROM sessions s JOIN users u ON u.id = s.user_id
                     WHERE s.token = ? AND s.expires_at > ?",
                    params![sha256(t.as_bytes()), now()],
                    |r| {
                        Ok(User {
                            id: r.get(0)?,
                            name: r.get(1)?,
                            email: r.get(2)?,
                        })
                    },
                )
                .optional()?,
        ))
    }
}

impl FromRequestParts<Arc<App>> for User {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, app: &Arc<App>) -> Res<Self> {
        Visitor::from_request_parts(p, app)
            .await?
            .0
            .ok_or_else(|| Fail(StatusCode::UNAUTHORIZED, "Sign in first.".into()))
    }
}

/// Who is calling, for rate limits only.
pub struct Caller(pub String);

impl FromRequestParts<Arc<App>> for Caller {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, app: &Arc<App>) -> Res<Self> {
        let direct = p
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string());
        // Only the last address was added by our own proxy; the rest is whatever
        // the caller claimed.
        let forwarded = app.set.behind_proxy.then(|| {
            let v = p.headers.get_all("x-forwarded-for").iter().next_back()?;
            Some(v.to_str().ok()?.rsplit(',').next()?.trim().to_string())
        });
        Ok(Caller(network(
            &forwarded.flatten().or(direct).unwrap_or_default(),
        )))
    }
}

/// One home or phone gets a whole block of IPv6 addresses, so the block is what counts.
fn network(ip: &str) -> String {
    match ip.parse::<Ipv6Addr>() {
        Ok(v6) if v6.to_ipv4_mapped().is_none() => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        _ => ip.into(),
    }
}

pub fn hash_password(p: &str) -> Res<String> {
    Ok(Argon2::default()
        .hash_password(p.as_bytes(), &SaltString::generate(&mut OsRng))
        .map_err(broken)?
        .to_string())
}

fn matches(p: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(p.as_bytes(), &h).is_ok())
}

fn good_password(p: &str) -> Res<()> {
    match p.chars().count() {
        0..10 => Err(bad("Use a password of at least 10 characters.")),
        10..=200 => Ok(()),
        _ => Err(bad("Use a password of at most 200 characters.")),
    }
}

fn good_email(e: &str) -> Res<String> {
    let e = e.trim().to_lowercase();
    let ok = e.len() <= 254
        && !e
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "<>()[]\\,;:\"".contains(c))
        && e.parse::<lettre::Address>().is_ok()
        && e.split_once('@').is_some_and(|(a, b)| {
            !a.is_empty() && b.contains('.') && !b.contains('@') && !b.starts_with('.') && !b.ends_with('.')
        });
    if ok {
        Ok(e)
    } else {
        Err(bad("Check the email address."))
    }
}

fn start_session(app: &App, user: i64) -> Res<SetCookie> {
    let t = token();
    let db = app.db();
    db.execute("DELETE FROM sessions WHERE expires_at <= ?", [now()])?;
    db.execute(
        "INSERT INTO sessions VALUES (?,?,?)",
        params![sha256(t.as_bytes()), user, in_seconds(MONTH)],
    )?;
    Ok(set_cookie(app, &t, MONTH))
}

fn set_cookie(app: &App, value: &str, age: i64) -> SetCookie {
    let secure = if app.set.https() { "; Secure" } else { "" };
    AppendHeaders([(
        header::SET_COOKIE,
        format!("{COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={age}{secure}"),
    )])
}

#[derive(Deserialize)]
pub struct SignUp {
    name: String,
    email: String,
    password: String,
    #[serde(default)]
    invite: String,
}

pub async fn sign_up(
    State(app): State<Arc<App>>,
    Caller(ip): Caller,
    Json(q): Json<SignUp>,
) -> Res<impl IntoResponse> {
    // A whole club at an event can share one address.
    app.limit(format!("signup {ip}"), 200, 60)?;
    let name = text("Your name", &q.name, 1, 80)?;
    let email = good_email(&q.email)?;
    good_password(&q.password)?;
    if app.set.invite_only {
        let db = app.db();
        // The very first account belongs to whoever set the site up.
        let first = !db.prepare("SELECT 1 FROM users")?.exists([])?;
        if !first && crate::groups::invited(&db, &q.invite).is_err() {
            return Err(denied("You need an invite link from a group to sign up here."));
        }
    }
    let hash = off_thread(move || hash_password(&q.password)).await??;
    let id = {
        let db = app.db();
        // Looked at again: someone else may have been first while the password was hashed.
        if app.set.invite_only
            && db.prepare("SELECT 1 FROM users")?.exists([])?
            && crate::groups::invited(&db, &q.invite).is_err()
        {
            return Err(denied("You need an invite link from a group to sign up here."));
        }
        let added = db.execute(
            "INSERT OR IGNORE INTO users (name, email, password, created_at) VALUES (?,?,?,?)",
            params![name, email, hash, now()],
        )?;
        if added == 0 {
            return Err(conflict(
                "There is already an account with that email. Sign in instead.",
            ));
        }
        db.last_insert_rowid()
    };
    Ok((start_session(&app, id)?, Json(json!({ "ok": true }))))
}

#[derive(Deserialize)]
pub struct SignIn {
    email: String,
    password: String,
}

pub async fn sign_in(
    State(app): State<Arc<App>>,
    Caller(ip): Caller,
    Json(q): Json<SignIn>,
) -> Res<impl IntoResponse> {
    let email = q.email.trim().to_lowercase();
    let (this, any) = (
        format!("signin {ip} {}", sha256(email.as_bytes())),
        format!("signin {ip}"),
    );
    app.limit(any.clone(), 300, 15)?;
    app.limit(this.clone(), 10, 15)?;
    let found: Option<(i64, String)> = app
        .db()
        .query_row("SELECT id, password FROM users WHERE email = ?", [&email], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?;
    let id = off_thread(move || match found {
        Some((id, hash)) => matches(&q.password, &hash).then_some(id),
        None => {
            // Take as long as a real check, so timing does not reveal who has an account.
            let _ = hash_password(&q.password);
            None
        }
    })
    .await?
    .ok_or_else(|| {
        Fail(
            StatusCode::UNAUTHORIZED,
            "That email and password do not match.".into(),
        )
    })?;
    app.forgive(&this);
    app.forgive(&any);
    Ok((start_session(&app, id)?, Json(json!({ "ok": true }))))
}

pub async fn sign_out(State(app): State<Arc<App>>, h: HeaderMap) -> Res<impl IntoResponse> {
    if let Some(t) = cookie(&h) {
        app.db()
            .execute("DELETE FROM sessions WHERE token = ?", [sha256(t.as_bytes())])?;
    }
    Ok((set_cookie(&app, "", 0), Json(json!({ "ok": true }))))
}

pub async fn me(State(app): State<Arc<App>>, Visitor(v): Visitor) -> Res<Json<Value>> {
    let Some(u) = v else { return Ok(Json(Value::Null)) };
    let db = app.db();
    let groups = db
        .prepare(
            "SELECT g.slug, g.name, m.role,
               (SELECT count(*) FROM proofs p JOIN drives d ON d.id = p.drive_id
                 WHERE d.group_id = g.id AND p.status = 'pending' AND p.user_id IS NOT m.user_id
                   AND NOT EXISTS (SELECT 1 FROM team t WHERE t.proof_id = p.id AND t.user_id = m.user_id))
             FROM members m JOIN groups g ON g.id = m.group_id WHERE m.user_id = ? ORDER BY g.name",
        )?
        .query_map([u.id], |r| {
            let role: String = r.get(2)?;
            let waiting: i64 = if role == "organiser" { r.get(3)? } else { 0 };
            Ok(json!({"slug": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "role": role, "waiting": waiting}))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let notify: bool = db.query_row("SELECT notify FROM users WHERE id = ?", [u.id], |r| r.get(0))?;
    Ok(Json(
        json!({ "name": u.name, "email": u.email, "groups": groups, "notify": notify }),
    ))
}

#[derive(Deserialize)]
pub struct Change {
    name: Option<String>,
    current: Option<String>,
    password: Option<String>,
}

async fn confirm(app: &App, user: i64, password: String) -> Res<()> {
    app.limit(format!("confirm {user}"), 10, 15)?;
    let hash: String = app
        .db()
        .query_row("SELECT password FROM users WHERE id = ?", [user], |r| r.get(0))?;
    if off_thread(move || matches(&password, &hash)).await? {
        Ok(())
    } else {
        Err(denied("That is not your current password."))
    }
}

pub async fn change_me(
    State(app): State<Arc<App>>,
    u: User,
    h: HeaderMap,
    Json(q): Json<Change>,
) -> Res<Json<Value>> {
    if let Some(n) = q.name {
        let n = text("Your name", &n, 1, 80)?;
        app.db()
            .execute("UPDATE users SET name = ? WHERE id = ?", params![n, u.id])?;
    }
    if let Some(p) = q.password {
        good_password(&p)?;
        confirm(&app, u.id, q.current.unwrap_or_default()).await?;
        let hash = off_thread(move || hash_password(&p)).await??;
        let db = app.db();
        db.execute("UPDATE users SET password = ? WHERE id = ?", params![hash, u.id])?;
        // Every other device has to sign in again.
        db.execute(
            "DELETE FROM sessions WHERE user_id = ? AND token <> ?",
            params![u.id, sha256(cookie(&h).unwrap_or_default().as_bytes())],
        )?;
        db.execute("DELETE FROM resets WHERE user_id = ?", [u.id])?;
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Leave {
    password: String,
}

/// Deletes the account, its photos and its names. Approved amounts stay in the
/// groups' totals and in the record, with nothing left that says whose they were.
pub async fn delete_me(State(app): State<Arc<App>>, u: User, Json(q): Json<Leave>) -> Res<impl IntoResponse> {
    confirm(&app, u.id, q.password).await?;
    let codes: Vec<String> = {
        let mut db = app.db();
        let stuck: Option<String> = db
            .query_row(
                "SELECT g.name FROM members m JOIN groups g ON g.id = m.group_id
                 WHERE m.user_id = ?1 AND m.role = 'organiser'
                   AND NOT EXISTS (SELECT 1 FROM members o WHERE o.group_id = g.id AND o.role = 'organiser' AND o.user_id <> ?1)
                   AND EXISTS (SELECT 1 FROM members o WHERE o.group_id = g.id AND o.user_id <> ?1)
                 LIMIT 1",
                [u.id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(g) = stuck {
            return Err(conflict(format!(
                "You are the only organiser of {g}. Make someone else an organiser first."
            )));
        }
        let tx = db.transaction()?;
        // Groups with nobody else in them go too, unless they have certificates.
        // Those stay readable, but the invite stops working because nobody would be in charge.
        const ALONE: &str = "id IN (SELECT group_id FROM members WHERE user_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM members o WHERE o.group_id = groups.id AND o.user_id <> ?1)";
        const KEPT: &str = "id IN (SELECT d.group_id FROM drives d JOIN proofs p ON p.drive_id = d.id
            WHERE p.status IN ('approved','revoked'))";
        let codes = tx
            .prepare(&format!(
                "SELECT code FROM proofs WHERE user_id = ?1 OR drive_id IN
                   (SELECT id FROM drives WHERE group_id IN (SELECT id FROM groups WHERE {ALONE} AND NOT {KEPT}))"
            ))?
            .query_map([u.id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        tx.execute(
            &format!("DELETE FROM groups WHERE {ALONE} AND NOT {KEPT}"),
            [u.id],
        )?;
        tx.execute(
            &format!("UPDATE groups SET join_code = ?2 WHERE {ALONE}"),
            params![u.id, token()],
        )?;
        tx.execute(
            "DELETE FROM proofs WHERE user_id = ? AND status IN ('pending','rejected')",
            [u.id],
        )?;
        forget(&tx, "user_id = ?", u.id)?;
        crate::team::forget(&tx, u.id)?;
        tx.execute("DELETE FROM users WHERE id = ?", [u.id])?;
        tx.commit()?;
        crate::db::scrub(&db);
        codes
    };
    for c in codes {
        crate::proofs::remove_files(&app, &c);
    }
    Ok((set_cookie(&app, "", 0), Json(json!({ "ok": true }))))
}

/// Blanks everything about a person from matching proofs.
pub fn forget(c: &Connection, which: &str, id: i64) -> rusqlite::Result<usize> {
    c.execute(
        &format!(
            "UPDATE proofs SET person_name = NULL, person_salt = NULL, note = '', look = '', before_look = NULL,
             taken_on = NULL, has_photo = 0, is_public = 0 WHERE {which}"
        ),
        [id],
    )
}

/// Makes a one-time link's token, for the person running the server to pass on.
pub fn make_reset(app: &App, email: &str) -> Result<String, String> {
    let db = app.db();
    let t = token();
    db.execute("DELETE FROM resets WHERE expires_at <= ?", [now()])
        .map_err(|e| e.to_string())?;
    let n = db
        .execute(
            "INSERT INTO resets SELECT ?, id, ? FROM users WHERE email = ?",
            params![
                sha256(t.as_bytes()),
                in_seconds(24 * 3600),
                email.trim().to_lowercase()
            ],
        )
        .map_err(|e| e.to_string())?;
    if n == 0 {
        Err(format!("no account uses {email}"))
    } else {
        Ok(t)
    }
}

/// What the pages need to know about how this site is set up.
pub async fn site_info(State(app): State<Arc<App>>) -> Json<Value> {
    Json(json!({ "mail": app.set.mail.is_some(), "invite_only": app.set.invite_only }))
}

#[derive(Deserialize)]
pub struct Notify {
    on: bool,
}

/// Turning emails on takes a click in a first email, so nobody can have them
/// sent to an address that isn't theirs.
pub async fn notify(State(app): State<Arc<App>>, u: User, Json(q): Json<Notify>) -> Res<Json<Value>> {
    if !q.on {
        let db = app.db();
        db.execute("UPDATE users SET notify = 0 WHERE id = ?", [u.id])?;
        db.execute("DELETE FROM confirms WHERE user_id = ?", [u.id])?;
        return Ok(Json(json!({ "ok": true })));
    }
    if app.set.mail.is_none() {
        return Err(bad("This site doesn't send email."));
    }
    app.limit(format!("notify {}", u.id), 3, 60)?;
    let t = token();
    {
        let db = app.db();
        db.execute("DELETE FROM confirms WHERE expires_at <= ?", [now()])?;
        db.execute(
            "INSERT INTO confirms VALUES (?,?,?)",
            params![sha256(t.as_bytes()), u.id, in_seconds(24 * 3600)],
        )?;
    }
    let text = format!(
        "To get an email when your proof is checked, or when proof is waiting for you to check, open this link \
         within 24 hours:\n{}/confirm#{t}\n\nIf you didn't ask for this, ignore it and you won't hear from us again.\n",
        app.set.url
    );
    app.post(u.email, "Turn on GreenProof emails", text);
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Confirm {
    token: String,
}

pub async fn confirm_notify(
    State(app): State<Arc<App>>,
    Caller(ip): Caller,
    Json(q): Json<Confirm>,
) -> Res<Json<Value>> {
    app.limit(format!("confirm-mail {ip}"), 200, 60)?;
    let mut db = app.db();
    let tx = db.transaction()?;
    let n = tx.execute(
        "UPDATE users SET notify = 1 WHERE id = (SELECT user_id FROM confirms WHERE token = ? AND expires_at > ?)",
        params![sha256(q.token.as_bytes()), now()],
    )?;
    if n == 0 {
        return Err(bad(
            "This link has expired. Turn emails on again from your account page.",
        ));
    }
    tx.execute(
        "DELETE FROM confirms WHERE token = ?",
        [sha256(q.token.as_bytes())],
    )?;
    tx.commit()?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Forgot {
    email: String,
}

/// Answers the same way, and as fast, whether or not the account exists.
pub async fn forgot(
    State(app): State<Arc<App>>,
    Caller(ip): Caller,
    Json(q): Json<Forgot>,
) -> Res<Json<Value>> {
    if app.set.mail.is_none() {
        return Err(bad(
            "This site doesn't send email. Ask whoever runs it for a reset link.",
        ));
    };
    let email = good_email(&q.email)?;
    app.limit(format!("forgot {ip}"), 60, 60)?;
    app.limit(format!("forgot {}", sha256(email.as_bytes())), 3, 60)?;
    if let Ok(t) = make_reset(&app, &email) {
        let text = format!(
            "Someone asked to reset the GreenProof password for this address.\n\n\
             Choose a new one here within 24 hours:\n{}/reset#{t}\n\n\
             If it wasn't you, ignore this email. Your password stays the same.\n",
            app.set.url
        );
        app.post(email, "Reset your GreenProof password", text);
    }
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
pub struct Reset {
    token: String,
    password: String,
}

pub async fn reset(
    State(app): State<Arc<App>>,
    Caller(ip): Caller,
    Json(q): Json<Reset>,
) -> Res<impl IntoResponse> {
    app.limit(format!("reset {ip}"), 60, 60)?;
    good_password(&q.password)?;
    let hash = off_thread(move || hash_password(&q.password)).await??;
    let id: i64 = {
        let mut db = app.db();
        let tx = db.transaction()?;
        let id: i64 = tx
            .query_row(
                "SELECT user_id FROM resets WHERE token = ? AND expires_at > ?",
                params![sha256(q.token.as_bytes()), now()],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(|| bad("This link has been used or has expired. Ask for a new one."))?;
        tx.execute("UPDATE users SET password = ? WHERE id = ?", params![hash, id])?;
        tx.execute("DELETE FROM resets WHERE user_id = ?", [id])?;
        tx.execute("DELETE FROM sessions WHERE user_id = ?", [id])?;
        tx.commit()?;
        id
    };
    Ok((start_session(&app, id)?, Json(json!({ "ok": true }))))
}
