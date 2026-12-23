//! Writes the newest hash of the record to Sui, so that nobody, including
//! whoever runs this server, can quietly rewrite anything before it.
//!
//! This calls the `sui` command line tool, which already holds the key and
//! keeps up with the network's protocol.

use crate::{App, record, util::now};
use rusqlite::{OptionalExtension, params};
use serde_json::Value;
use std::process::Command;

pub struct Target {
    pub package: String,
    pub record: String,
    pub cap: String,
    pub network: String,
}

impl Target {
    pub fn from_env() -> Result<Self, String> {
        let get = |k: &str| {
            std::env::var(k).ok().filter(|v| !v.is_empty()).ok_or(format!(
                "{k} is not set. See \"Timestamp the record on Sui\" in the README."
            ))
        };
        Ok(Target {
            package: get("SUI_PACKAGE")?,
            record: get("SUI_RECORD")?,
            cap: get("SUI_CAP")?,
            network: get("SUI_NETWORK")?,
        })
    }
}

pub fn run(app: &App, to: &Target) -> Result<String, String> {
    let db = app.db();
    let err = |e: rusqlite::Error| e.to_string();
    let entries = record::all(&db).map_err(err)?;
    record::check(&entries).map_err(|e| format!("not sending: the record does not add up, {e}"))?;
    let Some(last) = entries.last() else {
        return Ok("The record is empty, so there is nothing to timestamp.".into());
    };
    let done: Option<i64> = db
        .query_row("SELECT seq FROM anchors WHERE seq = ?", [last.seq], |r| r.get(0))
        .optional()
        .map_err(err)?;
    if done.is_some() {
        return Ok(format!("Entry {} is already on Sui.", last.seq));
    }
    drop(db);

    let out = Command::new(std::env::var("SUI_BIN").unwrap_or("sui".into()))
        .args([
            "client",
            "call",
            "--package",
            &to.package,
            "--module",
            "record",
            "--function",
            "checkpoint",
        ])
        .args([
            "--args",
            &to.record,
            &to.cap,
            &last.seq.to_string(),
            &format!("0x{}", last.hash),
            "0x6",
            "--json",
        ])
        .output()
        .map_err(|e| format!("could not run the sui tool: {e}"))?;
    let said = String::from_utf8_lossy(&out.stdout);
    let digest = said
        .find('{')
        .and_then(|i| serde_json::from_str::<Value>(&said[i..]).ok())
        .and_then(|v| succeeded(&v))
        .ok_or_else(|| {
            format!(
                "Sui did not accept it.\n{said}{}",
                String::from_utf8_lossy(&out.stderr)
            )
        })?;
    app.db()
        .execute(
            "INSERT INTO anchors VALUES (?,?,?,?,?)",
            params![last.seq, last.hash, to.network, digest, now()],
        )
        .map_err(err)?;
    Ok(format!("Entry {} is on Sui {}: {digest}", last.seq, to.network))
}

fn succeeded(v: &Value) -> Option<String> {
    let ok = v.pointer("/effects/status/status").and_then(Value::as_str) == Some("success");
    ok.then(|| v["digest"].as_str().map(String::from)).flatten()
}
