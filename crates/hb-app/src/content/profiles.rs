use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub const PROFILES_KEY: &str = "panda:profiles:v1";

pub const CORS: [(&str, &str); 5] = [
    ("Access-Control-Allow-Origin", "*"),
    ("Access-Control-Allow-Methods", "GET,POST,DELETE,OPTIONS"),
    ("Access-Control-Allow-Headers", "Content-Type,Upgrade,Authorization"),
    ("Access-Control-Allow-Credentials", "true"),
    ("Access-Control-Max-Age", "86400"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaStats {
    pub g: i64,
    pub a: i64,
    pub og: i64,
    pub w: i64,
    pub l: i64,
    pub d: i64,
    pub m: i64,
    pub tc: i64,
    pub sh: i64,
    pub ps: i64,
    pub cl: i64,
    pub bm: i64,
    pub bn: i64,
}

fn number_or_zero<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(js_number(Some(&value)))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaAccent {
    pub t: String,
    #[serde(default)]
    pub a: String,
    #[serde(default)]
    pub b: String,
    #[serde(default, deserialize_with = "number_or_zero")]
    pub d: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PandaProfile {
    pub name: String,
    pub uid: String,
    pub tag: Option<PandaAccent>,
    pub col: Option<PandaAccent>,
    pub img: Option<String>,
    pub ava: Option<String>,
    pub gava: Option<String>,
    pub banner: Option<String>,
    pub stats: Option<PandaStats>,
    pub ctry: String,
    pub card: Option<Value>,
    pub t: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsonResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ServerEvent {

    Profile(Value),

    Remove { uid: String, names: Vec<String> },

    List(Vec<PandaProfile>),
}

impl ServerEvent {

    pub fn to_json(&self) -> Value {
        match self {
            Self::Profile(profile) => {
                serde_json::json!({ "type": "profile", "p": profile })
            }
            Self::Remove { uid, names } => {
                serde_json::json!({ "type": "remove", "uid": uid, "names": names })
            }
            Self::List(list) => serde_json::json!({ "type": "list", "list": list }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SocketMessage {
    Publish { profile: Value },
    Sync,
}

pub fn parse_socket_message(text: &str) -> Option<SocketMessage> {
    let value: Value = serde_json::from_str(text).ok()?;
    match value.get("type")?.as_str()? {
        "publish" if js_truthy(value.get("profile")) => Some(SocketMessage::Publish {
            profile: value.get("profile")?.clone(),
        }),
        "sync" => Some(SocketMessage::Sync),
        _ => None,
    }
}

#[derive(Default)]
pub struct Profiles {
    entries: BTreeMap<String, PandaProfile>,
    order: Vec<String>,
}
impl Profiles {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self, key: &str) -> Option<&PandaProfile> {
        self.entries.get(key)
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.order.iter()
    }
    pub fn values(&self) -> impl Iterator<Item = &PandaProfile> {
        self.order.iter().map(|k| &self.entries[k])
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.entries.contains_key(key)
    }
    pub fn insert(&mut self, key: String, profile: PandaProfile) {
        if !self.entries.contains_key(&key) {
            self.order.push(key.clone())
        }
        self.entries.insert(key, profile);
    }
    pub fn remove(&mut self, key: &str) -> Option<PandaProfile> {
        let p = self.entries.remove(key)?;
        self.order.retain(|k| k != key);
        Some(p)
    }
    fn into_list(mut self) -> Vec<PandaProfile> {
        self.order
            .into_iter()
            .filter_map(|k| self.entries.remove(&k))
            .filter(|p| !p.name.is_empty())
            .collect()
    }
}
impl Serialize for Profiles {
    fn serialize<S: serde::Serializer>(&self, ser: S) -> Result<S::Ok, S::Error> {
        ser.collect_map(self.keys().zip(self.values()))
    }
}
impl<'de> Deserialize<'de> for Profiles {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct InOrder;
        impl<'de> serde::de::Visitor<'de> for InOrder {
            type Value = Profiles;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("profile object keyed by uid/name")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                mut map: M,
            ) -> Result<Profiles, M::Error> {
                let mut profiles = Profiles::new();
                while let Some((key, p)) = map.next_entry()? {
                    profiles.insert(key, p);
                }
                Ok(profiles)
            }
        }
        d.deserialize_map(InOrder)
    }
}

pub trait ProfileStore {
    fn get(&self, key: &str) -> Option<String>;
    fn put(&mut self, key: &str, value: String);

    fn get_backup(&self, key: &str) -> Option<String> {
        let _ = key;
        None
    }
}

#[derive(Clone, Debug, Default)]
pub struct MemoryProfileStore {
    entries: BTreeMap<String, String>,
}

impl MemoryProfileStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ProfileStore for MemoryProfileStore {
    fn get(&self, key: &str) -> Option<String> {
        self.entries.get(key).cloned()
    }

    fn put(&mut self, key: &str, value: String) {
        self.entries.insert(key.to_string(), value);
    }
}

fn cors_headers() -> BTreeMap<String, String> {
    CORS.iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect()
}

pub fn json(status: u16, body: Value, extra: &[(&str, &str)]) -> JsonResponse {
    let mut headers = cors_headers();
    headers.insert("Content-Type".to_string(), "application/json".to_string());
    headers.insert("Cache-Control".to_string(), "no-store".to_string());
    for (key, value) in extra {
        headers.insert((*key).to_string(), (*value).to_string());
    }
    JsonResponse {
        status,
        headers,
        body,
    }
}

pub fn json_plain(status: u16, body: Value) -> JsonResponse {
    json(status, body, &[])
}

#[derive(Clone, Debug, PartialEq)]
pub enum Route {

    Options { upgrade: Option<String> },

    ListProfiles { light: bool },

    GetProfile {
        uid: Option<String>,
        name: Option<String>,
    },

    PostProfile { body: Option<Value> },

    DeleteProfile { uid: Option<String> },

    ClearProfiles,

    WebSocket,

    NotFound,
}

pub fn handle<S: ProfileStore + ?Sized>(route: Route, store: &mut S) -> JsonResponse {
    handle_at(route, store, now_ms())
}

pub fn handle_with_events<S: ProfileStore + ?Sized>(
    route: Route,
    store: &mut S,
) -> (JsonResponse, Vec<ServerEvent>) {
    handle_with_events_at(route, store, now_ms())
}

pub fn handle_at<S: ProfileStore + ?Sized>(
    route: Route,
    store: &mut S,
    now_ms: i64,
) -> JsonResponse {
    handle_with_events_at(route, store, now_ms).0
}

pub fn handle_with_events_at<S: ProfileStore + ?Sized>(
    route: Route,
    store: &mut S,
    now_ms: i64,
) -> (JsonResponse, Vec<ServerEvent>) {
    let mut events = Vec::new();
    let response = match route {
        Route::Options { upgrade } => {
            let mut headers = cors_headers();
            let raw = upgrade.unwrap_or_default();
            if raw.eq_ignore_ascii_case("websocket") {
                headers.insert("Connection".to_string(), "Upgrade".to_string());
                headers.insert("Upgrade".to_string(), raw);
            }

            JsonResponse {
                status: 204,
                headers,
                body: Value::Null,
            }
        }
        Route::ListProfiles { light } => {
            let profiles = load_profiles(store);
            let mut list = profiles.into_list();
            if light {
                for profile in &mut list {
                    profile.card = None;
                }
            }
            json_plain(200, serde_json::json!({ "ok": 1, "list": list }))
        }
        Route::GetProfile { uid, name } => {
            let profiles = load_profiles(store);
            let uid = uid.unwrap_or_default();
            let name = name.unwrap_or_default();
            let mut found = None;
            for profile in profiles.values() {
                if !uid.is_empty() && !profile.uid.is_empty() && profile.uid == uid {
                    found = Some(profile);
                    break;
                }
                if !name.is_empty()
                    && !profile.name.is_empty()
                    && profile.name.to_lowercase() == name.to_lowercase()
                {
                    found = Some(profile);
                    break;
                }
            }
            match found {
                Some(profile) => json_plain(200, serde_json::json!({ "ok": 1, "p": profile })),
                None => json_plain(200, serde_json::json!({ "ok": 0, "e": "nf" })),
            }
        }
        Route::PostProfile { body } => {
            let Some(body) = body else {
                return (
                    json_plain(400, serde_json::json!({ "ok": 0, "e": "json" })),
                    events,
                );
            };
            let mut profiles = load_profiles(store);
            let Some(profile) = build_profile(&mut profiles, &body, now_ms) else {
                return (
                    json_plain(400, serde_json::json!({ "ok": 0, "e": "name" })),
                    events,
                );
            };
            save_profiles(store, &profiles);
            events.push(ServerEvent::Profile(
                serde_json::to_value(&profile).unwrap_or_default(),
            ));
            json_plain(200, serde_json::json!({ "ok": 1, "v": "5" }))
        }
        Route::DeleteProfile { uid } => {
            let mut profiles = load_profiles(store);
            let uid = uid.unwrap_or_default();
            if uid.is_empty() {
                return (
                    json_plain(400, serde_json::json!({ "ok": 0, "e": "uid" })),
                    events,
                );
            }
            let mut removed = 0usize;
            let keys: Vec<String> = profiles.keys().cloned().collect();
            let mut names = Vec::new();
            for key in keys {
                let matches = profiles
                    .get(&key)
                    .map(|profile| profile.uid == uid)
                    .unwrap_or(false);
                if matches {
                    if let Some(profile) = profiles.remove(&key) {
                        names.push(profile.name);
                    }
                    removed += 1;
                }
            }
            if removed > 0 {
                save_profiles(store, &profiles);
                events.push(ServerEvent::Remove { uid, names });
            }
            json_plain(200, serde_json::json!({ "ok": 1, "removed": removed }))
        }
        Route::ClearProfiles => {
            let mut profiles = load_profiles(store);
            let removed = profiles.len();
            if removed > 0 {
                let keys: Vec<String> = profiles.keys().cloned().collect();
                for key in keys {
                    profiles.remove(&key);
                }
                save_profiles(store, &profiles);
                events.push(ServerEvent::List(Vec::new()));
            }
            json_plain(200, serde_json::json!({ "ok": 1, "removed": removed }))
        }
        Route::WebSocket | Route::NotFound => {
            json_plain(404, serde_json::json!({ "ok": 0, "e": "404" }))
        }
    };
    (response, events)
}

pub fn load_profiles<S: ProfileStore + ?Sized>(store: &S) -> Profiles {
    let Some(raw) = store
        .get(PROFILES_KEY)
        .or_else(|| store.get_backup(PROFILES_KEY))
    else {
        return Profiles::new();
    };
    serde_json::from_str::<Profiles>(&raw).unwrap_or_default()
}

pub fn save_profiles<S: ProfileStore + ?Sized>(store: &mut S, profiles: &Profiles) {
    if let Ok(raw) = serde_json::to_string(profiles) {
        store.put(PROFILES_KEY, raw);
    }
}

pub fn list_of(profiles: &Profiles) -> Vec<PandaProfile> {
    profiles
        .values()
        .filter(|profile| !profile.name.is_empty())
        .cloned()
        .collect()
}

fn js_truthy(value: Option<&Value>) -> bool {
    match value {
        None => false,
        Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number
            .as_f64()
            .map(|n| n != 0.0 && !n.is_nan())
            .unwrap_or(false),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

fn js_string_to_number(text: &str) -> f64 {
    let text = text.trim();
    if text.is_empty() {
        return 0.0;
    }
    if let Some(hex) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        return u64::from_str_radix(hex, 16)
            .map(|n| n as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(bin) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
        return u64::from_str_radix(bin, 2)
            .map(|n| n as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(oct) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
        return u64::from_str_radix(oct, 8)
            .map(|n| n as f64)
            .unwrap_or(f64::NAN);
    }
    text.parse::<f64>().unwrap_or(f64::NAN)
}

fn js_array_join(items: &[Value]) -> String {
    items
        .iter()
        .map(|value| match value {
            Value::Null => String::new(),
            Value::Array(inner) => js_array_join(inner),
            _ => js_string(Some(value)),
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn js_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(true)) => 1.0,
        Some(Value::Bool(false)) => 0.0,
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => js_string_to_number(text),
        Some(Value::Array(items)) => match items.len() {
            0 => 0.0,
            1 => js_number(items.first()),
            _ => js_string_to_number(&js_array_join(items)),
        },
        Some(Value::Object(_)) => f64::NAN,
    }
}

fn js_string(value: Option<&Value>) -> String {
    match value {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(items)) => js_array_join(items),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

fn js_string_or_empty(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        _ => js_string(value),
    }
}

fn js_slice(text: &str, max_units: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut units = 0usize;
    for character in text.chars() {
        let width = character.len_utf16();
        if units + width > max_units {
            break;
        }
        units += width;
        out.push(character);
    }
    out
}

fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

fn stat_number(value: Option<&Value>) -> i64 {
    let number = js_number(value);
    if number.is_finite() && number >= 0.0 {
        number.floor() as i64
    } else {
        0
    }
}

pub fn sanitize_stats(stats: &Value) -> Option<PandaStats> {
    let map = match stats {
        Value::Object(map) => Some(map),
        Value::Array(_) => None,
        _ => return None,
    };
    let field = |key: &str| stat_number(map.and_then(|map| map.get(key)));
    Some(PandaStats {
        g: field("g"),
        a: field("a"),
        og: field("og"),
        w: field("w"),
        l: field("l"),
        d: field("d"),
        m: field("m"),
        tc: field("tc"),
        sh: field("sh"),
        ps: field("ps"),
        cl: field("cl"),
        bm: field("bm"),
        bn: field("bn"),
    })
}

fn build_accent(value: Option<&Value>) -> Option<PandaAccent> {
    let map = match value {
        Some(Value::Object(map)) => Some(map),

        _ => None,
    };
    let t = map.and_then(|map| map.get("t"));
    if !js_truthy(t) || matches!(t, Some(Value::String(text)) if text == "none") {
        return None;
    }
    let d = js_number(map.and_then(|map| map.get("d")));
    Some(PandaAccent {
        t: js_slice(&js_string(t), 8),
        a: js_slice(&js_string_or_empty(map.and_then(|map| map.get("a"))), 7),
        b: js_slice(&js_string_or_empty(map.and_then(|map| map.get("b"))), 7),

        d: if d == 0.0 || d.is_nan() { 0.0 } else { d },
    })
}

fn has_key(body: &Value, key: &str) -> bool {
    matches!(body, Value::Object(map) if map.contains_key(key))
}

fn string_with_limit(value: Option<&Value>, max_units: usize) -> Option<String> {
    match value {
        Some(Value::String(text)) if utf16_len(text) <= max_units => Some(text.clone()),
        _ => None,
    }
}

fn carry_string(
    prev: Option<&PandaProfile>,
    field: impl Fn(&PandaProfile) -> Option<String>,
) -> Option<String> {
    prev.and_then(field).filter(|text| !text.is_empty())
}

pub fn build_profile(profiles: &mut Profiles, body: &Value, now_ms: i64) -> Option<PandaProfile> {
    let object = match body {
        Value::Object(map) => Some(map),
        _ => None,
    };
    let field = |key: &str| object.and_then(|map| map.get(key));

    let name = match field("name") {
        Some(Value::String(text)) => js_slice(text.trim(), 24),
        _ => String::new(),
    };
    if name.is_empty() {
        return None;
    }

    let uid = match field("uid") {
        Some(Value::String(text)) if !text.trim().is_empty() => js_slice(text.trim(), 48),
        _ => String::new(),
    };
    let legacy_id = format!("n{}", name.to_lowercase());
    let id = if uid.is_empty() {
        legacy_id.clone()
    } else {
        format!("u{uid}")
    };

    let tag = build_accent(field("tag"));
    let col = build_accent(field("col"));

    let prev = profiles.get(&id).cloned().or_else(|| {
        if !uid.is_empty() && legacy_id != id {
            profiles.get(&legacy_id).cloned()
        } else {
            None
        }
    });
    let prev = prev.as_ref();

    let banner = if has_key(body, "banner") {
        string_with_limit(field("banner"), 3_600_000)
    } else {
        carry_string(prev, |profile| profile.banner.clone())
    };
    let stats = if has_key(body, "stats") {
        match field("stats") {
            Some(stats @ (Value::Object(_) | Value::Array(_))) => sanitize_stats(stats),
            _ => None,
        }
    } else {
        prev.and_then(|profile| profile.stats.clone())
    };
    let img = if has_key(body, "img") {
        string_with_limit(field("img"), 2_200_000)
    } else {
        carry_string(prev, |profile| profile.img.clone())
    };
    let ava = if has_key(body, "ava") {
        string_with_limit(field("ava"), 2_200_000)
    } else {
        carry_string(prev, |profile| profile.ava.clone())
    };
    let gava = if has_key(body, "gava") {
        match field("gava") {
            Some(Value::String(text)) if !text.is_empty() => Some(js_slice(text, 8)),
            _ => None,
        }
    } else {
        carry_string(prev, |profile| profile.gava.clone())
    };

    let raw_country = match field("ctry") {
        Some(Value::String(text)) => text.trim().to_uppercase(),
        _ => String::new(),
    };
    let country_bytes = raw_country.as_bytes();
    let ctry = if country_bytes.len() == 2 && country_bytes.iter().all(u8::is_ascii_uppercase) {
        raw_country
    } else {
        prev.map(|profile| profile.ctry.clone()).unwrap_or_default()
    };

    let card = if has_key(body, "card") {
        match field("card") {
            Some(card @ Value::Object(_)) => {
                let size_ok = serde_json::to_string(card)
                    .map(|text| utf16_len(&text) <= 1_000_000)
                    .unwrap_or(false);
                if size_ok {
                    Some(card.clone())
                } else {
                    prev.and_then(|profile| profile.card.clone())
                }
            }
            _ => None,
        }
    } else {
        prev.and_then(|profile| profile.card.clone())
    };

    if !uid.is_empty() && legacy_id != id {
        if let Some(legacy) = profiles.get(&legacy_id) {
            if legacy.uid.is_empty() {
                profiles.remove(&legacy_id);
            }
        }
    }

    let profile = PandaProfile {
        name,
        uid,
        tag,
        col,
        img,
        ava,
        gava,
        banner,
        stats,
        ctry,
        card,
        t: now_ms,
    };
    profiles.insert(id, profile.clone());
    Some(profile)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

