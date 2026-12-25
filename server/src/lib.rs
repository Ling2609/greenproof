pub mod anchor;
pub mod auth;
pub mod backup;
pub mod db;
pub mod demo;
pub mod error;
pub mod groups;
pub mod mail;
pub mod photo;
pub mod preview;
pub mod proofs;
pub mod record;
pub mod team;
pub mod util;
pub mod web;

use error::{Res, broken};
use rusqlite::Connection;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Settings {
    /// The address people use, without a slash at the end.
    pub url: String,
    /// Set when a proxy in front adds X-Forwarded-For.
    pub behind_proxy: bool,
    /// Only people with an invite link can sign up, and only organisers can start groups.
    pub invite_only: bool,
    pub mail: Option<mail::Mail>,
}

impl Settings {
    /// On https, cookies are marked Secure.
    pub fn https(&self) -> bool {
        self.url.starts_with("https://")
    }
}

pub struct App {
    db: Mutex<Connection>,
    pub photos: PathBuf,
    pub set: Settings,
    tries: Mutex<HashMap<String, Vec<Instant>>>,
    /// Decoding photos is the only memory-hungry work, so only two at a time.
    pub decoding: tokio::sync::Semaphore,
}

impl App {
    /// Sends an email in the background. Does nothing if the site has no mail server.
    pub fn post(&self, to: String, subject: &'static str, text: String) {
        if let Some(mail) = self.set.mail.clone() {
            tokio::spawn(async move {
                if let Err(e) = mail.send(&to, subject, text).await {
                    eprintln!("error: could not send \"{subject}\": {e}");
                }
            });
        }
    }

    pub fn open(data: PathBuf, set: Settings) -> Result<Arc<App>, String> {
        let photos = data.join("photos");
        std::fs::create_dir_all(&photos).map_err(|e| format!("cannot create {}: {e}", photos.display()))?;
        let db =
            db::open(&data.join("greenproof.db")).map_err(|e| format!("cannot open the database: {e}"))?;
        Ok(Arc::new(App {
            db: Mutex::new(db),
            photos,
            set,
            tries: Mutex::default(),
            decoding: tokio::sync::Semaphore::new(1),
        }))
    }

    /// Queries here are short, so one connection behind a lock is enough and
    /// keeps every read-then-write free of races.
    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Allows `max` calls per `minutes` for each key.
    pub fn limit(&self, key: String, max: usize, minutes: u64) -> Res<()> {
        let mut all = self.tries.lock().unwrap_or_else(|e| e.into_inner());
        if all.len() > 10_000 {
            all.retain(|_, v| v.last().is_some_and(|t| t.elapsed() < Duration::from_secs(3600)));
            if all.len() > 10_000 {
                all.clear();
            }
        }
        let hits = all.entry(key).or_default();
        hits.retain(|t| t.elapsed() < Duration::from_secs(minutes * 60));
        if hits.len() >= max {
            return Err(error::Fail(
                axum::http::StatusCode::TOO_MANY_REQUESTS,
                format!("Too many tries. Wait {minutes} minutes and try again."),
            ));
        }
        hits.push(Instant::now());
        Ok(())
    }

    /// Takes back one call, so that only the ones that fail count.
    pub fn forgive(&self, key: &str) {
        let mut all = self.tries.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hits) = all.get_mut(key) {
            hits.pop();
        }
    }
}

/// Runs slow work without holding up other requests.
pub async fn off_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(broken)
}
