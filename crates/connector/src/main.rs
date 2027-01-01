use std::{env, path::PathBuf, sync::Arc};

use anyhow::Context;
use pontway_connector::{http, identity, link::Links};
use tokio::net::TcpListener;

const DEFAULT_LISTEN: &str = "0.0.0.0:8080";
const DEFAULT_DATA_DIR: &str = "/data";
const DEFAULT_ALLOWED_HOSTS: &str = "pontway-connector";

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let listen = setting("PONTWAY_LISTEN", DEFAULT_LISTEN);
    let data_dir = PathBuf::from(setting("PONTWAY_DATA_DIR", DEFAULT_DATA_DIR));
    let allowed_hosts = parse_hosts(&setting("PONTWAY_ALLOWED_HOSTS", DEFAULT_ALLOWED_HOSTS));
    // An empty list would make the MCP library accept every host.
    anyhow::ensure!(!allowed_hosts.is_empty(), "PONTWAY_ALLOWED_HOSTS is empty");

    let links = Arc::new(Links::bind(identity::load_or_create(&data_dir)?).await?);
    let listener = TcpListener::bind(&listen)
        .await
        .with_context(|| format!("could not listen on {listen}"))?;
    println!("PontWay connector {}", env!("CARGO_PKG_VERSION"));
    println!("Endpoint ID: {}", links.id());
    println!(
        "Listening on {listen}, for host {}",
        allowed_hosts.join(", ")
    );

    axum::serve(listener, http::router(Arc::clone(&links), allowed_hosts))
        .with_graceful_shutdown(shutdown())
        .await?;
    links.close().await;
    Ok(())
}

fn setting(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn parse_hosts(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|host| !host.is_empty())
        .map(str::to_owned)
        .collect()
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
