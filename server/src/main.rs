use greenproof::{App, anchor, auth, demo, record, web};
use std::{net::SocketAddr, path::PathBuf, process::ExitCode};

const HELP: &str = "\
greenproof                     start the website
greenproof demo                fill an empty database with sample data
greenproof reset-link EMAIL    make a one-day link for someone who forgot their password
greenproof check [FILE]        check that the record, or a downloaded copy of it, is intact
greenproof anchor              write the record's newest hash to Sui
greenproof backup FILE         copy the database safely while the site is running

Settings (environment variables)
  DATA_DIR      where the database and photos are kept    ./data
  ADDR          address to listen on                      127.0.0.1:3001
  PUBLIC_URL    the address people use                    http://localhost:3001
  TRUST_PROXY   1 if a proxy sets X-Forwarded-For         off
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
            url.starts_with("https://"),
            env("TRUST_PROXY", "") == "1",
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
        ["backup", file] => {
            if std::path::Path::new(file).exists() {
                return Err(format!("{file} already exists"));
            }
            open()?
                .db()
                .execute("VACUUM INTO ?", [file])
                .map_err(|e| e.to_string())?;
            Ok(format!("Saved {file}. Copy the photos folder as well."))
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
