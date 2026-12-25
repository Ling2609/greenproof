//! Sample data for trying the site out. The people are made up and the photos
//! are drawings that say so.

use crate::{
    App,
    auth::{User, hash_password},
    photo,
    proofs::{Claim, Verdict, decide, save},
    util::now,
};
use rusqlite::params;
use time::{Duration, OffsetDateTime};

const PASSWORD: &str = "greenproof-demo";

const MANGROVE: &[u8] = include_bytes!("../demo/mangrove.jpg");
const SEEDLINGS: &[u8] = include_bytes!("../demo/seedlings.jpg");
const RIVER: &[u8] = include_bytes!("../demo/river.jpg");
const RIVER_BEFORE: &[u8] = include_bytes!("../demo/river-before.jpg");
const BAGS: &[u8] = include_bytes!("../demo/bags.jpg");
const OIL: &[u8] = include_bytes!("../demo/oil.jpg");
const JARS: &[u8] = include_bytes!("../demo/jars.jpg");

fn day(ago: i64) -> String {
    (OffsetDateTime::now_utc() - Duration::days(ago))
        .date()
        .to_string()
}

pub fn fill(app: &App) -> Result<String, String> {
    let users: i64 = app
        .db()
        .query_row("SELECT count(*) FROM users", [], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if users > 0 {
        return Err("this database already has accounts in it, so sample data was not added".into());
    }
    build(app).map_err(|e| e.1)?;
    Ok(format!(
        "Sample data added. Sign in with the password {PASSWORD} as\n  \
         organiser@example.com   checks proofs\n  member@example.com      sends proofs"
    ))
}

fn build(app: &App) -> Result<(), crate::error::Fail> {
    let hash = hash_password(PASSWORD)?;
    let person = |name: &str, email: &str| -> Result<User, crate::error::Fail> {
        let db = app.db();
        db.execute(
            "INSERT INTO users (name, email, password, created_at) VALUES (?,?,?,?)",
            params![name, email, hash, now()],
        )?;
        Ok(User {
            id: db.last_insert_rowid(),
            name: name.into(),
            email: email.into(),
        })
    };
    let nadia = person("Nadia Rahman", "organiser@example.com")?;
    let wei = person("Tan Wei Jie", "member@example.com")?;
    let priya = person("Priya Nair", "priya@example.com")?;
    let hafiz = person("Hafiz Osman", "hafiz@example.com")?;

    let drive = |title: &str, about: &str, unit: &str, goal: f64, from: i64, to: i64| {
        let db = app.db();
        db.execute(
            "INSERT INTO drives (group_id, title, about, unit, goal, starts_on, ends_on, created_at)
             VALUES (1,?,?,?,?,?,?,?)",
            params![title, about, unit, goal, day(from), day(to), now()],
        )?;
        Ok::<_, rusqlite::Error>(db.last_insert_rowid())
    };
    {
        let db = app.db();
        db.execute(
            "INSERT INTO groups (slug, name, about, join_code, created_at) VALUES (?,?,?,?,?)",
            params![
                "kelab-alam-hijau", "Kelab Alam Hijau",
                "A student club that plants, cleans up and recycles around Kuala Lumpur. This is sample data.",
                crate::util::code(10), now()
            ],
        )?;
        for (u, role) in [
            (&nadia, "organiser"),
            (&wei, "member"),
            (&priya, "member"),
            (&hafiz, "organiser"),
        ] {
            db.execute("INSERT INTO members VALUES (1,?,?)", params![u.id, role])?;
        }
    }
    let trees = drive(
        "Mangrove planting, Kuala Selangor",
        "Photograph your seedlings after they are in the mud, with the row marker in view.",
        "trees",
        200.0,
        40,
        -20,
    )?;
    let river = drive(
        "Sungai Bunus river cleanup",
        "Weigh your bags at the sorting table before you photograph them.",
        "kg of litter",
        150.0,
        25,
        -5,
    )?;
    let oil = drive(
        "Used cooking oil collection",
        "Bring cooled oil in a closed bottle to the block B collection point.",
        "litres of oil",
        80.0,
        60,
        10,
    )?;

    let send = |u: &User, d, n, note: &str, ago, public, img| {
        let claim = Claim {
            amount: n,
            note: note.into(),
            done_on: day(ago),
            is_public: public,
            again: None,
            key: None,
        };
        let before = (img == RIVER).then(|| photo::read(RIVER_BEFORE)).transpose()?;
        save(app, u, d, claim, photo::read(img)?, before)
    };
    let yes = || Verdict {
        note: String::new(),
        amount: None,
        team: Vec::new(),
    };
    for (u, d, n, note, ago, public, img) in [
        (
            &priya,
            oil,
            12.5,
            "From our hostel kitchen, two weeks' worth.",
            30,
            true,
            OIL,
        ),
        (&hafiz, oil, 31.0, "Collected from four stalls.", 21, true, JARS),
        (
            &wei,
            trees,
            24.0,
            "Row 6, closest to the boardwalk.",
            12,
            true,
            MANGROVE,
        ),
        (
            &priya,
            trees,
            40.0,
            "Rows 7 and 8 with my coursemates.",
            12,
            true,
            SEEDLINGS,
        ),
        (
            &hafiz,
            river,
            38.5,
            "Mostly plastic bottles and one tyre.",
            6,
            true,
            RIVER,
        ),
    ] {
        let c = send(u, d, n, note, ago, public, img)?;
        if img == SEEDLINGS {
            app.db().execute(
                "INSERT INTO team (proof_id, user_id, name, salt) SELECT id, ?, ?, ? FROM proofs WHERE code = ?",
                params![hafiz.id, hafiz.name, crate::util::token(), c],
            )?;
        }
        let team = {
            let db = app.db();
            crate::team::ids(&db, crate::proofs::find(&db, &c)?.id)?
        };
        decide(app, &nadia, &c, "approve", Verdict { team, ..yes() })?;
    }
    let c = send(&wei, river, 90.0, "Six bags.", 6, false, BAGS)?;
    decide(
        app,
        &nadia,
        &c,
        "reject",
        Verdict {
            note: "The scale isn't in the photo. Can you send the one from the sorting table?".into(),
            amount: None,
            team: Vec::new(),
        },
    )?;
    send(
        &wei,
        river,
        19.0,
        "Six bags, scale in the photo this time.",
        6,
        true,
        BAGS,
    )?;
    send(&priya, trees, 24.0, "Row 6.", 3, false, MANGROVE)?;
    Ok(())
}
