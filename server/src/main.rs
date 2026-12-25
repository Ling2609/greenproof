use greenproof::{App, Settings, anchor, auth, backup, demo, groups, mail::Mail, proofs, record, web};
use std::{net::SocketAddr, path::PathBuf, process::ExitCode};

const HELP: &str = "\
greenproof                     start the website
greenproof demo                fill an empty database with sample data
greenproof reset-link EMAIL    make a one-day link for someone who forgot their password
greenproof check [FILE]        check that the record, or a downloaded copy of it, is intact
greenproof anchor              write the record's newest hash to Sui
greenproof backup FOLDER       copy the database and photos while the site is running
greenproof remove-group SLUG   delete a group and everything in it (SLUG is the end of its address)
greenproof remove-photo CODE   take down one proof's photos and names
greenproof test-mail EMAIL     send a test email, to check the mail settings

Settings (environment variables)
  DATA_DIR      where the database and photos are kept    ./data
  ADDR          address to listen on                      127.0.0.1:3001
  PUBLIC_URL    the address people use                    http://localhost:3001
  TRUST_PROXY   1 if a proxy sets X-Forwarded-For         off
  SIGNUPS       open, or invited to require an invite link  open
  SMTP_URL      mail server, for password resets          off
                such as smtps://user:password@mail.example.org
  MAIL_FROM     sender, such as GreenProof <hello@example.org>
";

fn env(k: &str, or: &str) -> String {
    std::env::var(k)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or(or.into())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[&str]) -> Result<String, String> {
    let url = env("PUBLIC_URL", "http://localhost:3001");
    let url = url.trim_end_matches('/');
    let open = || {
        App::open(
            PathBuf::from(env("DATA_DIR", "data")),
            Settings {
                url: url.into(),
                behind_proxy: env("TRUST_PROXY", "") == "1",
                invite_only: match env("SIGNUPS", "open").as_str() {
                    "open" => false,
                    "invited" => true,
                    _ => return Err("SIGNUPS must be open or invited".into()),
                },
                mail: match env("SMTP_URL", "").as_str() {
                    "" => None,
                    smtp => Some(Mail::new(smtp, &env("MAIL_FROM", ""))?),
                },
            },
        )
    };
    match args {
        [] | ["serve"] => {
            let app = open()?;
            let entries = record::all(&app.db()).map_err(|e| e.to_string())?;
            if let Err(e) = record::check(&entries) {
                eprintln!("WARNING: the record has been tampered with: {e}");
            }
            let addr: SocketAddr = env("ADDR", "127.0.0.1:3001")
                .parse()
                .map_err(|_| "ADDR must look like 0.0.0.0:3001")?;
            tokio::runtime::Runtime::new()
                .map_err(|e| e.to_string())?
                .block_on(serve(app, addr, url))
        }
        ["demo"] => demo::fill(&*open()?),
        ["reset-link", email] => {
            let t = auth::make_reset(&*open()?, email)?;
            Ok(format!(
                "Send them this link. It works once, for 24 hours:\n{url}/reset#{t}"
            ))
        }
        ["check"] => {
            let entries = record::all(&open()?.db()).map_err(|e| e.to_string())?;
            report(&entries)
        }
        ["check", file] => {
            let data = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
            let v: serde_json::Value = serde_json::from_slice(&data).map_err(|e| format!("{file}: {e}"))?;
            let entries: Vec<record::Entry> = serde_json::from_value(v["entries"].clone())
                .map_err(|_| format!("{file} is not a copy of a record"))?;
            report(&entries)
        }
        ["anchor"] => anchor::run(&*open()?, &anchor::Target::from_env()?),
        ["backup", folder] => backup::run(&*open()?, folder.as_ref()),
        ["remove-group", slug] => {
            groups::erase(&*open()?, slug).map_err(|e| e.1)?;
            Ok(format!("Deleted {slug}."))
        }
        ["remove-photo", code] => {
            proofs::take_down(&*open()?, code).map_err(|e| e.1)?;
            Ok("The photos and names are gone. If it was approved, the amount still counts; an organiser can withdraw the approval.".into())
        }
        ["test-mail", to] => {
            let app = open()?;
            let mail = app.set.mail.clone().ok_or("SMTP_URL is not set")?;
            tokio::runtime::Runtime::new()
                .map_err(|e| e.to_string())?
                .block_on(mail.send(
                    to,
                    "GreenProof can send email",
                    "The mail settings work.\n".into(),
                ))?;
            Ok(format!("Sent to {to}."))
        }
        ["help" | "--help" | "-h"] => Ok(HELP.into()),
        _ => Err(format!("unknown command\n\n{HELP}")),
    }
}

fn report(entries: &[record::Entry]) -> Result<String, String> {
    record::check(entries)?;
    Ok(match entries.last() {
        Some(e) => format!("All {} entries are intact.\nNewest hash: {}", e.seq, e.hash),
        None => "The record is empty.".into(),
    })
}

async fn serve(app: std::sync::Arc<App>, addr: SocketAddr, url: &str) -> Result<String, String> {
    let on = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("cannot listen on {addr}: {e}"))?;
    println!("GreenProof is running at {url}");
    axum::serve(
        on,
        web::router(app).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stop())
    .await
    .map_err(|e| e.to_string())?;
    Ok("Stopped.".into())
}

async fn stop() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("signals are available");
        tokio::select! { _ = ctrl_c => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}
