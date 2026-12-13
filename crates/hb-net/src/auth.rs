use std::fmt;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hb_proto::Writer;
use p256::ecdsa::{signature::Signer, Signature, SigningKey};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerAuthError {
    InvalidFormat,
    InvalidEncoding,
    InvalidPrivateKey,
    PublicPrivateMismatch,
    ChallengeTooLarge,
}

impl fmt::Display for PlayerAuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => f.write_str("expected an idkey.x.y.d HaxBall identity"),
            Self::InvalidEncoding => f.write_str("the identity contains invalid base64url data"),
            Self::InvalidPrivateKey => {
                f.write_str("the identity does not contain a valid P-256 private key")
            }
            Self::PublicPrivateMismatch => {
                f.write_str("the public and private parts of the identity do not match")
            }
            Self::ChallengeTooLarge => {
                f.write_str("the HaxBall authentication challenge is too large")
            }
        }
    }
}

impl std::error::Error for PlayerAuthError {}

#[derive(Clone)]
pub struct PlayerAuthIdentity {
    public_x: String,
    public_y: String,
    signing_key: SigningKey,
}

impl fmt::Debug for PlayerAuthIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlayerAuthIdentity(<private key redacted>)")
    }
}

impl PlayerAuthIdentity {

    pub fn from_idkey(value: &str) -> Result<Self, PlayerAuthError> {
        let value = value.trim();
        if value.len() > 1024 {
            return Err(PlayerAuthError::InvalidFormat);
        }
        let mut parts = value.split('.');
        if parts.next() != Some("idkey") {
            return Err(PlayerAuthError::InvalidFormat);
        }
        let x = parts.next().ok_or(PlayerAuthError::InvalidFormat)?;
        let y = parts.next().ok_or(PlayerAuthError::InvalidFormat)?;
        let d = parts.next().ok_or(PlayerAuthError::InvalidFormat)?;
        if parts.next().is_some() {
            return Err(PlayerAuthError::InvalidFormat);
        }

        let x_bytes = decode_coordinate(x)?;
        let y_bytes = decode_coordinate(y)?;
        let d_bytes = decode_coordinate(d)?;
        let signing_key = SigningKey::from_slice(&d_bytes)
            .map_err(|_| PlayerAuthError::InvalidPrivateKey)?;
        let point = signing_key.verifying_key().to_sec1_point(false);
        let public: &[u8] = point.as_ref();
        if public.len() != 65
            || public[0] != 0x04
            || &public[1..33] != x_bytes.as_slice()
            || &public[33..65] != y_bytes.as_slice()
        {
            return Err(PlayerAuthError::PublicPrivateMismatch);
        }

        Ok(Self {
            public_x: x.to_owned(),
            public_y: y.to_owned(),
            signing_key,
        })
    }

    pub fn sign_challenge(&self, challenge: &[u8]) -> Result<Vec<u8>, PlayerAuthError> {
        let mut payload = Writer::new(false);
        payload.string(&self.public_x);
        payload.string(&self.public_y);
        payload.bytes(challenge);
        let payload = payload.into_bytes();
        let payload_len =
            u16::try_from(payload.len()).map_err(|_| PlayerAuthError::ChallengeTooLarge)?;

        let signature: Signature = self.signing_key.sign(&payload);
        let signature = signature.to_bytes();
        let mut proof = Vec::with_capacity(3 + payload.len() + signature.len());
        proof.push(1);
        proof.extend_from_slice(&payload_len.to_be_bytes());
        proof.extend_from_slice(&payload);
        proof.extend_from_slice(signature.as_slice());
        Ok(proof)
    }
}

fn decode_coordinate(value: &str) -> Result<[u8; 32], PlayerAuthError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| PlayerAuthError::InvalidEncoding)?;
    bytes
        .try_into()
        .map_err(|_| PlayerAuthError::InvalidEncoding)
}

