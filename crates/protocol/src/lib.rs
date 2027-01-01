//! Messages and limits shared by the connector and the Windows client.

mod message;
mod token;

pub use message::{ErrorCode, MessageError, Operation, Request, Response, VERSION};
pub use token::{LinkToken, Secret, SecretHash, TokenError};

/// Protocol identifier negotiated in the connection handshake.
pub const ALPN: &[u8] = b"pontway/0";

/// Largest request the client reads before giving up.
pub const MAX_REQUEST_BYTES: usize = 16 * 1024;

/// Largest response the connector reads before giving up.
pub const MAX_RESPONSE_BYTES: usize = 256 * 1024;
