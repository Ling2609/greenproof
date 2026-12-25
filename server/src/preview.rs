//! What chat apps show under a shared link. They read the page without running
//! it, so the title and photo have to be in the HTML itself.

use crate::{App, record::reference, util::tidy_code};
use rusqlite::OptionalExtension;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Only says what a visitor without an account would see on that page.
pub fn tags(app: &App, path: &str) -> Option<String> {
    let (kind, id) = path.trim_end_matches('/').split_once('/')?;
    let (title, about, photo) = match kind {
        "p" => proof(app, id),
        "d" => drive(app, id),
        "g" => group(app, id),
        _ => return None,
    }
    .inspect_err(|e| eprintln!("error: link preview: {e}"))
    .ok()??;
    let (url, title, about) = (&app.set.url, escape(&title), escape(&about));
    let photo = photo.map_or(String::new(), |code| {
        format!(r#"<meta property="og:image" content="{url}/api/proofs/{code}/photo/thumb">"#)
    });
    Some(format!(
        r#"<meta property="og:site_name" content="GreenProof"><meta property="og:type" content="website"><meta property="og:title" content="{title}"><meta property="og:description" content="{about}">{photo}"#
    ))
}

type Found = rusqlite::Result<Option<(String, String, Option<String>)>>;

fn proof(app: &App, code: &str) -> Found {
    let code = tidy_code(code);
    app.db()
        .query_row(
            "SELECT p.amount, d.unit, p.person_name, d.title, g.name, p.has_photo, p.code,
               (SELECT count(*) FROM team WHERE proof_id = p.id),
               coalesce((SELECT body FROM record WHERE ref = ?2 ORDER BY seq LIMIT 1), '')
             FROM proofs p JOIN drives d ON d.id = p.drive_id JOIN groups g ON g.id = d.group_id
             WHERE p.code = ?1 AND p.status = 'approved'",
            [&code, &reference(&code)],
            |r| {
                let mut title = format!("{} {}", r.get::<_, f64>(0)?, r.get::<_, String>(1)?);
                match (r.get::<_, Option<String>>(2)?, r.get::<_, i64>(7)?) {
                    (Some(name), 0) => title += &format!(" by {name}"),
                    (Some(name), 1) => title += &format!(" by {name} and 1 other"),
                    (Some(name), n) => title += &format!(" by {name} and {n} others"),
                    (None, _) => {}
                }
                // As it was when it was approved, like on the page itself.
                let was: serde_json::Value =
                    serde_json::from_str(&r.get::<_, String>(8)?).unwrap_or_default();
                let now = |i| r.get::<_, String>(i);
                let about = format!(
                    "Checked and approved by {}, for {}. Open it to verify.",
                    was["group"].as_str().map_or_else(|| now(4), |s| Ok(s.into()))?,
                    was["drive"].as_str().map_or_else(|| now(3), |s| Ok(s.into()))?
                );
                let photo = r.get::<_, bool>(5)?.then(|| r.get(6)).transpose()?;
                Ok((title, about, photo))
            },
        )
        .optional()
}

fn drive(app: &App, id: &str) -> Found {
    app.db()
        .query_row(
            "SELECT d.title, d.unit, g.name,
               coalesce((SELECT sum(amount) FROM proofs WHERE drive_id = d.id AND status = 'approved'), 0)
             FROM drives d JOIN groups g ON g.id = d.group_id WHERE d.id = ?",
            [id],
            |r| {
                let (unit, group, total): (String, String, f64) = (r.get(1)?, r.get(2)?, r.get(3)?);
                let total = (total * 100.0).round() / 100.0;
                let about = if total > 0.0 {
                    format!("{total} {unit} so far, with {group}. Every photo was checked by an organiser.")
                } else {
                    format!("A drive by {group}. Every photo is checked by an organiser.")
                };
                Ok((r.get(0)?, about, None))
            },
        )
        .optional()
}

fn group(app: &App, slug: &str) -> Found {
    app.db()
        .query_row("SELECT name, about FROM groups WHERE slug = ?", [slug], |r| {
            let about: String = r.get(1)?;
            Ok((
                r.get(0)?,
                if about.is_empty() {
                    "See its drives and approved photos on GreenProof.".into()
                } else {
                    about
                },
                None,
            ))
        })
        .optional()
}
