//! Connection test build: answers pings and nothing else. It does not touch Blender.

use std::{sync::mpsc, thread, time::Duration};

use anyhow::bail;
use pontway_agent::{bind_relay_only, serve};
use pontway_protocol::{LinkToken, Secret};
use tokio::time::timeout;

/// Lines waiting to be shown. Beyond this they are dropped.
const PENDING_LINES: usize = 64;
const ONLINE_TIMEOUT: Duration = Duration::from_secs(20);

#[tokio::main]
async fn main() {
    let result = run().await;
    if let Err(error) = &result {
        eprintln!("\nERROR: {error:#}");
    }
    // Keeps the window readable when the file was opened with a double click.
    println!("\nPress Enter to close.");
    let _ = std::io::stdin().read_line(&mut String::new());
    std::process::exit(i32::from(result.is_err()));
}

async fn run() -> anyhow::Result<()> {
    println!("PontWay {} - connection test", env!("CARGO_PKG_VERSION"));
    println!("This version only answers a connection test. It does not access Blender or files.");
    println!("\nConnecting to the relay...");

    let endpoint = bind_relay_only().await?;
    if timeout(ONLINE_TIMEOUT, endpoint.online()).await.is_err() {
        endpoint.close().await;
        bail!("no relay could be reached. Check the internet connection, firewall or proxy.");
    }

    let secret = Secret::generate();
    let accepted = secret.hash();
    let token = LinkToken {
        endpoint_id: endpoint.id(),
        secret,
    };
    println!("Connected.\n\nPaste this token into LibreChat:\n");
    println!("{}\n", token.expose());
    println!("It works only while this window is open. Press Ctrl+C to stop.\n");

    // Selecting text in a Windows console pauses printing, which must not pause the answers.
    let (lines, pending) = mpsc::sync_channel::<&'static str>(PENDING_LINES);
    thread::spawn(move || pending.iter().for_each(|line| println!("- {line}")));

    serve(
        &endpoint,
        accepted,
        move |outcome| {
            let _ = lines.try_send(outcome);
        },
        async {
            let _ = tokio::signal::ctrl_c().await;
        },
    )
    .await;
    endpoint.close().await;
    println!("Stopped. The token no longer works.");
    Ok(())
}
