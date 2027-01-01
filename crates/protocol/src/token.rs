//! The link token: `pw1.<endpoint id>.<secret>`, both parts in lowercase hex.

use std::{fmt, str::FromStr};

use iroh_base::{EndpointId, SecretKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const PREFIX: &str = "pw1";
const KEY_BYTES: usize = 32;
const KEY_HEX_LEN: usize = KEY_BYTES * 2;

/// The token is malformed. Deliberately says nothing about its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("malformed link token")]
pub struct TokenError;

/// A 256-bit random value that proves the caller holds the link.
#[derive(Clone, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Secret([u8; KEY_BYTES]);

impl Secret {
    /// Creates a secret from the operating system's secure random source.
    pub fn generate() -> Self {
        // `SecretKey::generate` is 32 uniformly random bytes.
        Self(SecretKey::generate().to_bytes())
    }

    /// The only form of the secret that may be stored.
    pub fn hash(&self) -> SecretHash {
        SecretHash(Sha256::digest(self.0).into())
    }

    fn to_hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

impl FromStr for Secret {
    type Err = TokenError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if !is_lower_hex(value) {
            return Err(TokenError);
        }
        let bytes = (0..KEY_HEX_LEN)
            .step_by(2)
            .map(|start| u8::from_str_radix(&value[start..start + 2], 16))
            .collect::<Result<Vec<u8>, _>>()
            .map_err(|_| TokenError)?;
        Ok(Self(bytes.try_into().map_err(|_| TokenError)?))
    }
}

impl TryFrom<String> for Secret {
    type Error = TokenError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        value.parse()
    }
}

impl From<Secret> for String {
    fn from(secret: Secret) -> Self {
        secret.to_hex()
    }
}

/// SHA-256 of a [`Secret`]. A plain hash is enough because the input is 256 random bits.
#[derive(Debug, Clone)]
pub struct SecretHash([u8; KEY_BYTES]);

impl SecretHash {
    /// Compares in constant time.
    pub fn matches(&self, secret: &Secret) -> bool {
        self.0.ct_eq(&secret.hash().0).into()
    }
}

/// What the user pastes into the assistant: which computer, and proof of permission.
#[derive(Debug, Clone)]
pub struct LinkToken {
    pub endpoint_id: EndpointId,
    pub secret: Secret,
}

impl LinkToken {
    /// The full token, secret included. Show it to the user once and never log it.
    pub fn expose(&self) -> String {
        format!("{PREFIX}.{}.{}", self.endpoint_id, self.secret.to_hex())
    }
}

impl FromStr for LinkToken {
    type Err = TokenError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split('.');
        let (Some(PREFIX), Some(id), Some(secret), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(TokenError);
        };
        if !is_lower_hex(id) {
            return Err(TokenError);
        }
        Ok(Self {
            endpoint_id: id.parse().map_err(|_| TokenError)?,
            secret: secret.parse()?,
        })
    }
}

fn is_lower_hex(value: &str) -> bool {
    value.len() == KEY_HEX_LEN
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token() -> LinkToken {
        LinkToken {
            endpoint_id: SecretKey::generate().public(),
            secret: Secret::generate(),
        }
    }

    #[test]
    fn token_survives_a_round_trip() {
        let original = token();

        let parsed: LinkToken = original.expose().parse().unwrap();

        assert_eq!(parsed.endpoint_id, original.endpoint_id);
        assert!(original.secret.hash().matches(&parsed.secret));
    }

    #[test]
    fn malformed_tokens_are_rejected() {
        let good = token().expose();
        let bad = [
            String::new(),
            "{{PONTWAY_TOKEN}}".to_owned(),
            good.replacen("pw1", "pw2", 1),
            good.to_uppercase(),
            format!("{good}.extra"),
            format!("{good}0"),
            good[..good.len() - 1].to_owned(),
            format!(" {good}"),
            format!("pw1.{}.{}", "é".repeat(32), "0".repeat(64)),
        ];

        for value in bad {
            assert!(value.parse::<LinkToken>().is_err(), "accepted {value:?}");
        }
    }

    #[test]
    fn a_different_secret_does_not_match() {
        assert!(!Secret::generate().hash().matches(&Secret::generate()));
    }

    #[test]
    fn debug_output_hides_the_secret() {
        let token = token();

        let shown = format!("{token:?}");

        assert!(!shown.contains(&token.secret.to_hex()));
    }
}
