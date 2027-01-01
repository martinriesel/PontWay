//! The PontWay client: runs on the user's computer and decides every call.

use std::{future::Future, sync::Arc, time::Duration};

use anyhow::Context;
use iroh::{
    Endpoint,
    endpoint::{Connection, Incoming, QuicTransportConfig, VarInt, presets},
};
use pontway_protocol::{
    ALPN, ErrorCode, MAX_REQUEST_BYTES, Operation, Request, Response, SecretHash,
};
use tokio::{sync::Semaphore, time::timeout};

/// A caller that has not sent its request by then is dropped.
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long to wait for the connector to close after the answer was sent.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);
/// Strangers can start handshakes, so the number in progress is bounded.
const MAX_CONNECTIONS: usize = 8;
/// Most unread data one connection may hold in memory.
const RECEIVE_WINDOW_BYTES: u32 = 64 * 1024;

/// Opens the client's network endpoint.
///
/// Relay only: no IP transport, so there is no open port on this computer and its addresses
/// are not revealed to whoever tries to connect.
pub async fn bind_relay_only() -> anyhow::Result<Endpoint> {
    Endpoint::builder(presets::N0)
        .clear_ip_transports()
        .transport_config(transport_config())
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .context("could not start the network endpoint")
}

/// One request per connection is all the protocol needs. These limits must be part of the
/// handshake: lowering them afterwards does not take back what the peer was already granted.
pub fn transport_config() -> QuicTransportConfig {
    QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(VarInt::from_u32(1))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .receive_window(VarInt::from_u32(RECEIVE_WINDOW_BYTES))
        .build()
}

/// Answers calls until `shutdown` completes. `report` receives one fixed line per call
/// and must not block.
pub async fn serve(
    endpoint: &Endpoint,
    accepted: SecretHash,
    report: impl Fn(&'static str) + Send + Sync + 'static,
    shutdown: impl Future<Output = ()>,
) {
    let accepted = Arc::new(accepted);
    let report = Arc::new(report);
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    tokio::pin!(shutdown);

    loop {
        let incoming = tokio::select! {
            () = &mut shutdown => return,
            incoming = endpoint.accept() => match incoming {
                Some(incoming) => incoming,
                None => return,
            },
        };
        let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
            incoming.refuse();
            report("refused: too many connections");
            continue;
        };
        let (accepted, report) = (Arc::clone(&accepted), Arc::clone(&report));
        tokio::spawn(async move {
            let outcome = match timeout(EXCHANGE_TIMEOUT, handle(incoming, &accepted)).await {
                Ok(Ok(outcome)) => outcome,
                Ok(Err(_)) => "connection failed",
                Err(_) => "connection timed out",
            };
            report(outcome);
            drop(slot);
        });
    }
}

async fn handle(incoming: Incoming, accepted: &SecretHash) -> anyhow::Result<&'static str> {
    let connection = incoming.await?;
    exchange(&connection, accepted).await
}

async fn exchange(connection: &Connection, accepted: &SecretHash) -> anyhow::Result<&'static str> {
    let (mut send, mut recv) = connection.accept_bi().await?;
    let bytes = recv.read_to_end(MAX_REQUEST_BYTES).await?;
    let (response, outcome) = answer(&bytes, accepted);
    send.write_all(&response.encode()?).await?;
    send.finish()?;
    // The connector closes once it has read the answer. Closing here first could lose it.
    let _ = timeout(CLOSE_TIMEOUT, connection.closed()).await;
    Ok(outcome)
}

fn answer(bytes: &[u8], accepted: &SecretHash) -> (Response, &'static str) {
    let Ok(request) = Request::decode(bytes) else {
        return (
            Response::Error(ErrorCode::BadRequest),
            "refused: bad request",
        );
    };
    if !accepted.matches(&request.secret) {
        return (
            Response::Error(ErrorCode::Unauthorized),
            "refused: wrong token",
        );
    }
    match request.operation {
        Operation::Ping => (Response::Pong, "answered a connection test"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pontway_protocol::Secret;

    #[test]
    fn a_valid_secret_gets_an_answer() {
        let secret = Secret::generate();
        let bytes = Request::new(secret.clone(), Operation::Ping)
            .encode()
            .unwrap();

        assert_eq!(answer(&bytes, &secret.hash()).0, Response::Pong);
    }

    #[test]
    fn a_wrong_secret_is_refused() {
        let bytes = Request::new(Secret::generate(), Operation::Ping)
            .encode()
            .unwrap();

        let (response, _) = answer(&bytes, &Secret::generate().hash());

        assert_eq!(response, Response::Error(ErrorCode::Unauthorized));
    }

    #[test]
    fn garbage_is_refused() {
        let (response, _) = answer(b"not json", &Secret::generate().hash());

        assert_eq!(response, Response::Error(ErrorCode::BadRequest));
    }
}
