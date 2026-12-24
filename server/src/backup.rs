//! Copies everything into a folder that can be used as DATA_DIR straight away.

use crate::App;
use std::{collections::HashSet, fs, path::Path};

/// Safe while the site is running. Only new photos are copied, and photos that
/// people have deleted since the last backup are deleted from it too.
pub fn run(app: &App, to: &Path) -> Result<String, String> {
    let err = |e: std::io::Error| format!("{}: {e}", to.display());
    let photos = to.join("photos");
    fs::create_dir_all(&photos).map_err(err)?;
    if photos.canonicalize().map_err(err)? == app.photos.canonicalize().map_err(err)? {
        return Err("that is the folder the site is using. Pick another one".into());
    }
    // Written beside the old copy and swapped in, so a failure leaves the old one whole.
    let (new, db) = (to.join("greenproof.db.new"), to.join("greenproof.db"));
    if new.exists() {
        fs::remove_file(&new).map_err(err)?;
    }
    app.db()
        .execute("VACUUM INTO ?", [new.to_str().ok_or("that path can't be used")?])
        .map_err(|e| e.to_string())?;
    fs::rename(&new, &db).map_err(err)?;

    let names = |dir: &Path| -> std::io::Result<HashSet<_>> {
        fs::read_dir(dir)?.map(|f| f.map(|f| f.file_name())).collect()
    };
    let (here, there) = (names(&app.photos).map_err(err)?, names(&photos).map_err(err)?);
    for f in here.difference(&there) {
        match fs::copy(app.photos.join(f), photos.join(f)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(err(e)),
            _ => {}
        }
    }
    for f in there.difference(&here) {
        fs::remove_file(photos.join(f)).map_err(err)?;
    }
    Ok(format!(
        "Backed up to {} ({} photo files).",
        to.display(),
        here.len()
    ))
}
