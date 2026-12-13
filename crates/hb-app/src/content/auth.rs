use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hb_net::auth::{PlayerAuthError, PlayerAuthIdentity};
use p256::{
    ecdsa::SigningKey,
    elliptic_curve::Generate,
};
use std::fmt;

use super::local_storage;

pub const STORAGE_KEY: &str = "player_auth_key";

#[derive(Clone)]
pub struct AuthKey {
    text: String,
    signer: PlayerAuthIdentity,
}

impl fmt::Debug for AuthKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthKey(<private identity redacted>)")
    }
}

impl AuthKey {
    fn parse(text: &str) -> Result<Self, PlayerAuthError> {
        let text = text.trim();
        let signer = PlayerAuthIdentity::from_idkey(text)?;
        Ok(Self {
            text: text.to_owned(),
            signer,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub(crate) fn signer(&self) -> PlayerAuthIdentity {
        self.signer.clone()
    }
}

fn generate() -> AuthKey {
    let signing_key = SigningKey::generate();
    let point = signing_key.verifying_key().to_sec1_point(false);
    let public: &[u8] = point.as_ref();
    let x = URL_SAFE_NO_PAD.encode(&public[1..33]);
    let y = URL_SAFE_NO_PAD.encode(&public[33..65]);
    let d = URL_SAFE_NO_PAD.encode(signing_key.to_bytes().as_slice());
    AuthKey::parse(&format!("idkey.{x}.{y}.{d}"))
        .expect("a freshly generated P-256 identity is valid")
}

pub fn load() -> Result<Option<AuthKey>, PlayerAuthError> {
    match local_storage::get(STORAGE_KEY) {
        Some(text) => AuthKey::parse(&text).map(Some),
        None => Ok(None),
    }
}

pub fn ensure() -> Result<Option<AuthKey>, PlayerAuthError> {
    match load() {
        Ok(Some(key)) => Ok(Some(key)),
        Ok(None) => {
            let key = generate();
            local_storage::set(STORAGE_KEY, key.as_str());
            Ok(Some(key))
        }
        Err(error) => Err(error),
    }
}

pub fn save(text: &str) -> Result<AuthKey, PlayerAuthError> {
    let key = AuthKey::parse(text)?;
    local_storage::set(STORAGE_KEY, key.as_str());
    Ok(key)
}

pub fn regenerate() -> AuthKey {
    let key = generate();
    local_storage::set(STORAGE_KEY, key.as_str());
    key
}

pub fn label(key: &AuthKey) -> String {
    let x = key.as_str().split('.').nth(1).unwrap_or("");
    if x.len() > 14 {
        format!("idkey.{}…{}", &x[..10], &x[x.len() - 4..])
    } else {
        format!("idkey.{x}")
    }
}

