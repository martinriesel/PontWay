//! One JSON request and one JSON response per stream.

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Secret};

/// Version of the message format.
pub const VERSION: u32 = 0;

/// The message cannot be used. Never carries the message's content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MessageError {
    #[error("message too large")]
    TooLarge,
    #[error("malformed message")]
    Malformed,
    #[error("unsupported protocol version")]
    UnsupportedVersion,
}

/// What the connector asks the client to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    /// Answer without touching any program on the computer.
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u32,
    pub secret: Secret,
    pub operation: Operation,
}

impl Request {
    pub fn new(secret: Secret, operation: Operation) -> Self {
        Self {
            version: VERSION,
            secret,
            operation,
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, MessageError> {
        encode(self, MAX_REQUEST_BYTES)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MessageError> {
        let request: Self = decode(bytes, MAX_REQUEST_BYTES)?;
        if request.version != VERSION {
            return Err(MessageError::UnsupportedVersion);
        }
        Ok(request)
    }
}

/// Why the client refused or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Unauthorized,
    BadRequest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Response {
    Pong,
    Error(ErrorCode),
}

impl Response {
    pub fn encode(&self) -> Result<Vec<u8>, MessageError> {
        encode(self, MAX_RESPONSE_BYTES)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MessageError> {
        decode(bytes, MAX_RESPONSE_BYTES)
    }
}

fn encode(message: &impl Serialize, limit: usize) -> Result<Vec<u8>, MessageError> {
    let bytes = serde_json::to_vec(message).map_err(|_| MessageError::Malformed)?;
    if bytes.len() > limit {
        return Err(MessageError::TooLarge);
    }
    Ok(bytes)
}

fn decode<T: DeserializeOwned>(bytes: &[u8], limit: usize) -> Result<T, MessageError> {
    if bytes.len() > limit {
        return Err(MessageError::TooLarge);
    }
    serde_json::from_slice(bytes).map_err(|_| MessageError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_survives_a_round_trip() {
        let secret = Secret::generate();

        let bytes = Request::new(secret.clone(), Operation::Ping)
            .encode()
            .unwrap();
        let decoded = Request::decode(&bytes).unwrap();

        assert_eq!(decoded.operation, Operation::Ping);
        assert!(secret.hash().matches(&decoded.secret));
    }

    #[test]
    fn oversized_request_is_rejected_before_parsing() {
        let bytes = vec![b' '; MAX_REQUEST_BYTES + 1];

        assert_eq!(Request::decode(&bytes).unwrap_err(), MessageError::TooLarge);
    }

    #[test]
    fn other_versions_are_rejected() {
        let request = Request {
            version: VERSION + 1,
            ..Request::new(Secret::generate(), Operation::Ping)
        };

        let error = Request::decode(&request.encode().unwrap()).unwrap_err();

        assert_eq!(error, MessageError::UnsupportedVersion);
    }

    #[test]
    fn malformed_requests_are_rejected() {
        let secret = String::from(Secret::generate());
        let bad = [
            String::new(),
            "{}".to_owned(),
            r#"{"version":0,"operation":"ping"}"#.to_owned(),
            r#"{"version":0,"secret":"short","operation":"ping"}"#.to_owned(),
            format!(r#"{{"version":0,"secret":"{secret}","operation":"shell"}}"#),
            format!(r#"{{"version":0,"secret":"{secret}","operation":"ping","extra":1}}"#),
        ];

        for value in bad {
            let error = Request::decode(value.as_bytes()).unwrap_err();
            assert_eq!(error, MessageError::Malformed, "{value}");
        }
    }
}
