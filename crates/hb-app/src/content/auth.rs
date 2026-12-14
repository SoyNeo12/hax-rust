use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hb_net::auth::{PlayerAuthError, PlayerAuthIdentity};
use p256::{
    ecdsa::SigningKey,
    elliptic_curve::Generate,
};
use serde::{Deserialize, Serialize};
use std::fmt;

use super::local_storage;

pub const STORAGE_KEY: &str = "player_auth_key";
pub const PROFILES_KEY: &str = "pandaAuthProfiles";
pub const MAX_PROFILES: usize = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthProfile {
    pub id: String,
    pub name: String,
    pub key: String,
    #[serde(default)]
    pub settings: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AuthProfiles {
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub list: Vec<AuthProfile>,
}

impl AuthProfiles {
    pub fn active_profile(&self) -> Option<&AuthProfile> {
        self.list.iter().find(|profile| profile.id == self.active)
    }
}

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

    pub fn public_id(&self) -> &str {
        self.text.split('.').nth(1).unwrap_or("")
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

pub fn fresh() -> AuthKey {
    generate()
}

pub fn validate(text: &str) -> Result<AuthKey, PlayerAuthError> {
    AuthKey::parse(text)
}

pub fn load_profiles() -> AuthProfiles {
    local_storage::get(PROFILES_KEY)
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_profiles(profiles: &AuthProfiles) {
    if let Ok(raw) = serde_json::to_string(profiles) {
        local_storage::set(PROFILES_KEY, raw);
    }
}

pub fn ensure_profiles(nickname: &str) -> AuthProfiles {
    let mut profiles = load_profiles();
    if profiles.list.is_empty() {
        let key = ensure().ok().flatten().unwrap_or_else(generate);
        let id = key.public_id().to_string();
        profiles.list.push(AuthProfile {
            id: id.clone(),
            name: nickname.to_string(),
            key: key.as_str().to_string(),
            settings: String::new(),
        });
        profiles.active = id;
    }
    if !profiles.list.iter().any(|profile| profile.id == profiles.active) {
        profiles.active = profiles.list.first().map_or_else(String::new, |p| p.id.clone());
    }
    save_profiles(&profiles);
    profiles
}

