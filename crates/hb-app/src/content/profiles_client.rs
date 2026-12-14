use super::room_tags;
use serde::Deserialize;
use serde_json::Value;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::local_storage as storage;
use super::profiles::{PandaProfile, PandaStats};

pub const DEFAULT_SERVER: &str = "https://panda-sync2.neitoneo22.workers.dev";

#[derive(Clone, Debug, Default)]
pub struct ProfileSnapshot {
    pub own: Option<PandaProfile>,
    pub ranking: Vec<PandaProfile>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct ListResponse {
    ok: Option<serde_json::Value>,
    list: Option<Vec<PandaProfile>>,
    e: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct ProfileResponse {
    ok: Option<serde_json::Value>,
    p: Option<PandaProfile>,
    e: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct DeleteResult {
    pub ok: bool,
    pub removed: usize,
    pub error: Option<String>,
    pub uid: String,
}

enum Job {
    Publish(Value),
    Snapshot(mpsc::Sender<ProfileSnapshot>),
    RoomTags {
        nickname: String,
        reply: mpsc::Sender<room_tags::Tags>,
    },
    Player {
        query: String,
        reply: mpsc::Sender<Option<PandaProfile>>,
    },
    Delete(mpsc::Sender<DeleteResult>),
}
struct Request {
    server: String,
    uid: String,
    job: Job,
}
#[derive(Default)]
pub struct ProfileClient {
    worker: Option<mpsc::Sender<Request>>,
    receiver: Option<Receiver<ProfileSnapshot>>,
    detail: Option<Receiver<Option<PandaProfile>>>,
    tags: room_tags::Tags,
    tags_rx: Option<Receiver<room_tags::Tags>>,
    last_tags: Option<Instant>,
    delete_receiver: Option<Receiver<DeleteResult>>,
    notice_receiver: Option<Receiver<String>>,
    notice_server: String,
}
impl ProfileClient {
    fn enqueue(&mut self, uid: String, job: Job) {
        let request = Request {
            server: server_url(),
            uid,
            job,
        };
        let _ = self
            .worker
            .get_or_insert_with(|| {
                let (tx, rx) = mpsc::channel::<Request>();
                thread::spawn(move || {

                    let agent = ureq::AgentBuilder::new()
                        .redirects(0)
                        .timeout(Duration::from_secs(5))
                        .build();
                    for Request { server, uid, job } in rx {
                        match job {
                            Job::Player { query, reply } => {
                                let profile =
                                    get_json(&agent, &server, &format!("/profile?{query}"))
                                        .and_then(|v| {
                                            serde_json::from_value::<ProfileResponse>(v).ok()
                                        })
                                        .and_then(|r| r.p);
                                let _ = reply.send(profile);
                            }
                            Job::RoomTags { nickname, reply } => {
                                let _ =
                                    reply.send(room_tags::load(&agent, &server, &uid, &nickname));
                            }
                            Job::Snapshot(reply) => {
                                let _ = reply.send(fetch_snapshot(&agent, &server, &uid));
                            }
                            Job::Publish(profile) => {
                                if uid.is_empty() || profile["uid"].as_str() != Some(&uid) {
                                    continue;
                                }
                                let mut req = agent
                                    .post(&format!("{server}/profile"))
                                    .set("Content-Type", "application/json");
                                if let Some(token) = owner_capability(&server, &uid, true) {
                                    req = req.set("Authorization", &format!("Bearer {token}"));
                                }
                                if let Ok(body) = serde_json::to_string(&profile) {
                                    let _ = req.send_string(&body);
                                }
                            }
                            Job::Delete(reply) => {
                                let _ = reply.send(delete_on_server(&agent, &server, uid));
                            }
                        }
                    }
                });
                tx
            })
            .send(request);
    }

    pub fn request_room_tags(&mut self, name: &str) {
        if self.tags_rx.is_some()
            || self
                .last_tags
                .is_some_and(|t| t.elapsed() < Duration::from_secs(30))
            || !storage::with_value("pandaServer", |s| s.is_some_and(|s| !s.trim().is_empty()))
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.tags_rx = Some(rx);
        self.last_tags = Some(Instant::now());
        self.enqueue(
            crate::ui::profile_uid(),
            Job::RoomTags {
                nickname: name.into(),
                reply: tx,
            },
        );
    }
    pub fn poll_room_tags(&mut self) -> bool {
        let Some(rx) = &self.tags_rx else {
            return false;
        };
        match rx.try_recv() {
            Ok(tags) => {
                self.tags = tags;
                self.tags_rx = None;
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(_) => {
                self.tags_rx = None;
                false
            }
        }
    }
    pub fn room_tag(&self, name: &str) -> Option<&super::profiles::PandaAccent> {
        if self.tags.is_empty() {
            return None;
        }
        self.tags.get(&name.to_lowercase())
    }
    pub fn request(&mut self) {
        if self.deleting() {
            return;
        }
        let uid = crate::ui::profile_uid();
        if uid.is_empty() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.receiver = Some(receiver);
        self.enqueue(uid, Job::Snapshot(sender));
    }
    pub fn open_player(&mut self, p: &PandaProfile) {
        let query = if p.uid.is_empty() {
            format!("name={}", encode_component(&p.name))
        } else {
            format!("uid={}", encode_component(&p.uid))
        };
        let (tx, rx) = mpsc::channel();
        self.detail = Some(rx);
        self.enqueue(String::new(), Job::Player { query, reply: tx });
    }
    pub fn poll_player(&mut self) -> Option<PandaProfile> {
        let rx = self.detail.take()?;
        match rx.try_recv() {
            Ok(p) => p,
            Err(mpsc::TryRecvError::Empty) => {
                self.detail = Some(rx);
                None
            }
            Err(_) => None,
        }
    }
    pub fn publish(&mut self, profile: Value) {
        if !self.deleting() {
            self.enqueue(crate::ui::profile_uid(), Job::Publish(profile));
        }
    }

    pub fn delete_own(&mut self) {
        if self.deleting() {
            return;
        }
        self.receiver = None;
        let (sender, receiver) = mpsc::channel();
        self.delete_receiver = Some(receiver);
        self.enqueue(crate::ui::profile_uid(), Job::Delete(sender));
    }
    pub fn deleting(&self) -> bool {
        self.delete_receiver.is_some()
    }

    pub fn poll(&mut self) -> Option<ProfileSnapshot> {
        let receiver = self.receiver.take()?;
        match receiver.try_recv() {
            Ok(snapshot) => Some(snapshot),
            Err(mpsc::TryRecvError::Empty) => {
                self.receiver = Some(receiver);
                None
            }
            Err(mpsc::TryRecvError::Disconnected) => None,
        }
    }

    pub fn poll_delete(&mut self) -> Option<DeleteResult> {
        let receiver = self.delete_receiver.take()?;
        match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => {
                self.delete_receiver = Some(receiver);
                None
            }
            Err(mpsc::TryRecvError::Disconnected) => None,
        }
    }

    pub fn ensure_notice_listener(&mut self) {
        let server = server_url();
        if server.is_empty() {
            return;
        }
        if self.notice_server == server && self.notice_receiver.is_some() {
            return;
        }
        self.notice_server = server.clone();
        let (tx, rx) = mpsc::channel::<String>();
        self.notice_receiver = Some(rx);
        thread::spawn(move || listen_notices(server, tx));
    }

    pub fn poll_notice(&mut self) -> Option<String> {
        let rx = self.notice_receiver.as_mut()?;
        match rx.try_recv() {
            Ok(text) => Some(text),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.notice_receiver = None;
                None
            }
        }
    }
}

fn ws_url(server: &str) -> Option<String> {
    if let Some(rest) = server.strip_prefix("https://") {
        return Some(format!("wss://{rest}"));
    }
    if let Some(rest) = server.strip_prefix("http://") {
        return Some(format!("ws://{rest}"));
    }
    None
}

fn listen_notices(server: String, tx: mpsc::Sender<String>) {
    let Some(url) = ws_url(&server) else { return; };
    loop {
        let mut socket = match tungstenite::connect(&url) {
            Ok((socket, _)) => socket,
            Err(_) => {
                thread::sleep(Duration::from_secs(3));
                continue;
            }
        };
        let _ = socket.send(tungstenite::Message::Text(r#"{"type":"sync"}"#.into()));
        loop {
            let msg = match socket.read() {
                Ok(msg) => msg,
                Err(_) => break,
            };
            match msg {
                tungstenite::Message::Text(text) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&text) {
                        if v.get("type").and_then(|v| v.as_str()) == Some("notice")
                            && v.get("kind").and_then(|v| v.as_str()) == Some("wipe")
                        {
                            let text = v
                                .get("text")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Se han restablecido todas las estadísticas.")
                                .to_string();
                            let _ = tx.send(text);
                        }
                    }
                }
                tungstenite::Message::Ping(payload) => {
                    let _ = socket.send(tungstenite::Message::Pong(payload));
                }
                tungstenite::Message::Close(_) => break,
                _ => {}
            }
        }
        thread::sleep(Duration::from_secs(3));
    }
}

pub fn server_url() -> String {
    storage::get("pandaServer")
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_SERVER.to_string())
}

pub fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn owner_capability(server: &str, uid: &str, create: bool) -> Option<String> {
    let url = url::Url::parse(server).ok()?;
    if uid.is_empty()
        || url.scheme() != "https"
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }

    let key = format!("pandaOwner:{}:{uid}", url.as_str());
    if let Some(token) = storage::get(&key) {
        return Some(token);
    }
    if !create {
        return None;
    }
    let mut bytes = [0u8; 32];
    getrandom::getrandom(&mut bytes).ok()?;
    let mut token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    storage::edit(|e| {
        if let Some(stored) = e.get(&key) {
            token = stored.to_owned();
        } else {
            e.set(&key, &token);
        }
    });
    Some(token)
}
fn get_json(agent: &ureq::Agent, server: &str, path: &str) -> Option<Value> {
    let response = agent.get(&format!("{server}{path}")).call().ok()?;
    serde_json::from_str(&response.into_string().ok()?).ok()
}
fn delete_on_server(agent: &ureq::Agent, server: &str, uid: String) -> DeleteResult {
    let fail = |reason: &str| DeleteResult {
        error: Some(reason.into()),
        ..Default::default()
    };
    if uid.is_empty() || storage::get("pandaUid").as_deref() != Some(&uid) {
        return fail("UID no disponible");
    }
    let value = if let Some(reply) = super::worker::delete_local_own(server, &uid) {
        reply.body
    } else {
        let Some(token) = owner_capability(server, &uid, false) else {
            return fail("El servidor no tiene una clave de propietario para este perfil.");
        };
        let request = agent
            .delete(&format!(
                "{server}/profile/me?uid={}",
                encode_component(&uid)
            ))
            .set("Authorization", &format!("Bearer {token}"));
        let response = match request.call() {
            Ok(r) => r,
            Err(ureq::Error::Status(403, _)) => {
                return fail("El servidor no pudo verificar al propietario.")
            }
            Err(ureq::Error::Status(404, _)) => {
                return fail("Este servidor no admite borrado seguro.")
            }
            Err(_) => return fail("Sin respuesta del servidor."),
        };
        let Some(value) = response
            .into_string()
            .ok()
            .and_then(|b| serde_json::from_str::<Value>(&b).ok())
            .filter(|v| v["uid"].as_str() == Some(&uid))
        else {
            return fail("Confirmación de propietario inválida.");
        };
        value
    };
    if value["ok"].as_u64() != Some(1) || !matches!(value["removed"].as_u64(), Some(0 | 1)) {
        return fail("El servidor no confirmó el borrado.");
    }
    DeleteResult {
        ok: true,
        uid,
        removed: value["removed"].as_u64().unwrap_or(0) as usize,
        error: None,
    }
}

fn clear_entries(edit: &mut storage::Edit<'_>, uid: &str) {
    for key in ["pandaStatsCache", "pandaIndCache", "pandaRemoteCache"] {
        let Some(mut map) = edit
            .get(key)
            .and_then(|raw| serde_json::from_str::<serde_json::Map<String, Value>>(raw).ok())
        else {
            continue;
        };
        let old = map.len();
        map.retain(|k, v| {
            if key == "pandaRemoteCache" {
                v["u"]
                    .as_str()
                    .or_else(|| v["uid"].as_str())
                    .filter(|id| !id.is_empty())
                    .unwrap_or(k)
                    != uid
            } else {
                k != uid
            }
        });
        if map.len() != old {
            edit.set(key, Value::Object(map).to_string());
        }
    }
    for key in [
        "pandaProfileImg",
        "pandaBanner",
        "pandaColCard",
        "pandaTag",
        "pandaTagStyle",
    ] {
        edit.remove(key);
    }
}
pub fn clear_own_data(uid: &str) -> bool {
    let mut cleared = false;
    storage::edit(|e| {
        if !uid.is_empty() && e.get("pandaUid") == Some(uid) {
            clear_entries(e, uid);
            e.set("pandaProfileDeleted", uid);
            cleared = true;
        }
    });
    cleared
}

pub(super) fn is_ok(value: Option<&serde_json::Value>) -> bool {
    match value {
        Some(Value::Bool(true)) => true,
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0) != 0,
        Some(Value::String(text)) => !text.is_empty(),
        _ => false,
    }
}

fn fetch_snapshot(agent: &ureq::Agent, server: &str, uid: &str) -> ProfileSnapshot {
    let mut snapshot = ProfileSnapshot::default();

    match get_json(agent, server, "/profiles")
        .and_then(|value| serde_json::from_value::<ListResponse>(value).ok())
    {
        Some(response) if is_ok(response.ok.as_ref()) => {
            let mut list = response.list.unwrap_or_default();
            list.retain(|profile| !profile.name.is_empty());
            if !uid.is_empty() {
                snapshot.own = list.iter().find(|p| p.uid == uid).cloned();
            }
            list.sort_by_key(|p| std::cmp::Reverse(rank_key(p.stats.as_ref())));
            snapshot.ranking = list;
        }
        Some(response) => {
            snapshot.error = Some(response.e.unwrap_or_else(|| "list".to_string()));
        }
        None => snapshot.error = Some("network".to_string()),
    }

    if snapshot.own.is_none() && !uid.is_empty() && snapshot.error.is_some() {
        let profile_path = format!("/profile?uid={}", encode_component(uid));
        if let Some(response) = get_json(agent, server, &profile_path)
            .and_then(|value| serde_json::from_value::<ProfileResponse>(value).ok())
        {
            if is_ok(response.ok.as_ref()) {
                snapshot.own = response.p.filter(|p| p.uid == uid);
            }
        }
    }

    snapshot
}

pub fn rank_key(s: Option<&PandaStats>) -> (i64, i64, i64, i64) {
    s.map_or((0, 0, 0, 0), |s| {
        (
            s.g.saturating_mul(6)
                .saturating_add(s.a.saturating_mul(4))
                .saturating_add(s.w.saturating_mul(3))
                .saturating_add(s.m),
            s.g,
            s.a,
            s.m,
        )
    })
}

