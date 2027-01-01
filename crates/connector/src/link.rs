//! Carries one operation to the computer named in a token.

use std::time::{Duration, Instant};

use anyhow::Context;
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, ReadToEndError, presets},
};
use pontway_protocol::{
    ALPN, ErrorCode, LinkToken, MAX_RESPONSE_BYTES, Operation, Request, Response,
};
use tokio::{sync::Semaphore, time::timeout};

/// Shorter than Iroh's own limit of about 10 s, so the user gets an answer within 10 s.
const DIAL_TIMEOUT: Duration = Duration::from_secs(6);
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(3);
/// Anyone with access to the connector can make it dial, so that work is bounded.
const MAX_CALLS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    Direct,
    Relay,
    Unknown,
}

#[derive(Debug)]
pub struct PingReport {
    pub path: Path,
    pub dial: Duration,
    pub total: Duration,
}

/// Fixed texts only: these reach the user and the logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    #[error(
        "The computer is unavailable. Check that it is on, online and that PontWay is running."
    )]
    Unavailable,
    #[error("The computer refused this link token. Copy the current token from PontWay.")]
    Unauthorized,
    #[error("The connector is busy. Try again in a few seconds.")]
    Busy,
    #[error("The computer sent an unexpected answer. Check that both PontWay versions match.")]
    Protocol,
}

pub struct Links {
    endpoint: Endpoint,
    slots: Semaphore,
}

impl Links {
    /// Starts the connector's relay-only endpoint.
    pub async fn bind(key: SecretKey) -> anyhow::Result<Self> {
        let endpoint = Endpoint::builder(presets::N0)
            .clear_ip_transports()
            .secret_key(key)
            .bind()
            .await
            .context("could not start the network endpoint")?;
        Ok(Self::new(endpoint))
    }

    pub fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            slots: Semaphore::new(MAX_CALLS),
        }
    }

    pub fn id(&self) -> EndpointId {
        self.endpoint.id()
    }

    pub async fn close(&self) {
        self.endpoint.close().await;
    }

    /// Checks that the computer answers and accepts the token. Never retried.
    pub async fn ping(&self, token: &LinkToken) -> Result<PingReport, LinkError> {
        let _slot = self.slots.try_acquire().map_err(|_| LinkError::Busy)?;
        let started = Instant::now();
        let connection = timeout(DIAL_TIMEOUT, self.endpoint.connect(token.endpoint_id, ALPN))
            .await
            .map_err(|_| LinkError::Unavailable)?
            .map_err(|_| LinkError::Unavailable)?;
        let dial = started.elapsed();

        let request = Request::new(token.secret.clone(), Operation::Ping);
        let response = timeout(EXCHANGE_TIMEOUT, exchange(&connection, &request))
            .await
            .map_err(|_| LinkError::Unavailable)?;
        let path = current_path(&connection);
        connection.close(0u32.into(), b"done");

        match response? {
            Response::Pong => Ok(PingReport {
                path,
                dial,
                total: started.elapsed(),
            }),
            Response::Error(ErrorCode::Unauthorized) => Err(LinkError::Unauthorized),
            Response::Error(ErrorCode::BadRequest) => Err(LinkError::Protocol),
        }
    }
}

async fn exchange(connection: &Connection, request: &Request) -> Result<Response, LinkError> {
    let bytes = request.encode().map_err(|_| LinkError::Protocol)?;
    let (mut send, mut recv) = connection
        .open_bi()
        .await
        .map_err(|_| LinkError::Unavailable)?;
    send.write_all(&bytes)
        .await
        .map_err(|_| LinkError::Unavailable)?;
    send.finish().map_err(|_| LinkError::Unavailable)?;
    let answer = recv
        .read_to_end(MAX_RESPONSE_BYTES)
        .await
        .map_err(|error| match error {
            ReadToEndError::TooLong => LinkError::Protocol,
            ReadToEndError::Read(_) => LinkError::Unavailable,
        })?;
    Response::decode(&answer).map_err(|_| LinkError::Protocol)
}

fn current_path(connection: &Connection) -> Path {
    let paths = connection.paths();
    match paths.iter().find(|path| path.is_selected()) {
        Some(path) if path.is_relay() => Path::Relay,
        Some(path) if path.is_ip() => Path::Direct,
        _ => Path::Unknown,
    }
}
