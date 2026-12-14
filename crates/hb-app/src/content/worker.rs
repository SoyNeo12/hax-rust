use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use base64::Engine as _;
use serde_json::Value;
use sha1::{Digest as _, Sha1};

use super::local_storage as storage;
use super::profiles::{self, ProfileStore, ServerEvent};

const MAX_BODY: usize = 12 * 1024 * 1024;
const DEFAULT_PORT: u16 = 47580;
const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

type Subscriber = Arc<Mutex<TcpStream>>;
#[derive(Default)]
struct Hub<S> {
    subscribers: Mutex<Vec<Subscriber>>,
    store: Mutex<S>,
}
impl<S: ProfileStore> Hub<S> {
    fn broadcast(&self, event: &ServerEvent, except: Option<&Subscriber>) {
        let text = event.to_json().to_string();
        let subscribers = self.subscribers.lock().unwrap().clone();
        for dest in subscribers {
            if except.is_some_and(|s| Arc::ptr_eq(s, &dest)) {
                continue;
            }
            if write_ws_text(&dest.lock().unwrap(), &text).is_err() {
                self.remove(&dest);
            }
        }
    }
    fn remove(&self, who: &Subscriber) {
        self.subscribers
            .lock()
            .unwrap()
            .retain(|s| !Arc::ptr_eq(s, who));
    }
    fn route(&self, route: profiles::Route, except: Option<&Subscriber>) -> profiles::JsonResponse {

        let mut store = self.store.lock().unwrap();
        let (response, events) = profiles::handle_with_events(route, &mut *store);
        for e in events {
            self.broadcast(&e, except);
        }
        response
    }
}

fn websocket_accept(key: &str) -> String {
    let mut sha = Sha1::new();
    sha.update(key.as_bytes());
    sha.update(WS_GUID.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(sha.finalize())
}

fn write_ws_text(stream: &TcpStream, text: &str) -> std::io::Result<()> {
    let bytes = text.as_bytes();
    let mut stream = stream;
    stream.write_all(&[0x81])?;
    match bytes.len() {
        len if len < 126 => stream.write_all(&[len as u8])?,
        len if len <= u16::MAX as usize => {
            stream.write_all(&[126])?;
            stream.write_all(&(len as u16).to_be_bytes())?;
        }
        len => {
            stream.write_all(&[127])?;
            stream.write_all(&(len as u64).to_be_bytes())?;
        }
    }
    stream.write_all(bytes)?;
    stream.flush()
}

fn read_ws_text(stream: &mut TcpStream) -> Option<String> {
    let mut head = [0_u8; 2];
    stream.read_exact(&mut head).ok()?;
    if head[0] & 0x0f != 0x01 {
        return None;
    }
    let mut len = (head[1] & 0x7f) as usize;
    if len == 126 {
        let mut extra = [0_u8; 2];
        stream.read_exact(&mut extra).ok()?;
        len = u16::from_be_bytes(extra) as usize;
    } else if len == 127 {
        let mut extra = [0_u8; 8];
        stream.read_exact(&mut extra).ok()?;
        len = u64::from_be_bytes(extra).try_into().ok()?;
    }
    if len > MAX_BODY {
        return None;
    }
    let masked = head[1] & 0x80 != 0;
    let mut mask = [0_u8; 4];
    if masked {
        stream.read_exact(&mut mask).ok()?;
    }
    let mut payload = vec![0_u8; len];
    stream.read_exact(&mut payload).ok()?;
    if masked {
        for (index, byte) in payload.iter_mut().enumerate() {
            *byte ^= mask[index % 4];
        }
    }
    String::from_utf8(payload).ok()
}

fn handle_websocket<S: ProfileStore>(hub: &Hub<S>, mut stream: TcpStream, key: String) {
    let accept = websocket_accept(&key);
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\n\
         Upgrade: websocket\r\n\
         Connection: Upgrade\r\n\
         Sec-WebSocket-Accept: {accept}\r\n\r\n"
    );
    if stream.write_all(handshake.as_bytes()).is_err() {
        return;
    }
    let Ok(clone) = stream.try_clone() else {
        return;
    };
    let dest = Arc::new(Mutex::new(clone));
    {
        let store = hub.store.lock().unwrap();
        let initial = ServerEvent::List(profiles::list_of(&profiles::load_profiles(&*store)));
        if write_ws_text(&dest.lock().unwrap(), &initial.to_json().to_string()).is_err() {
            return;
        }
        hub.subscribers.lock().unwrap().push(dest.clone());
    }
    while let Some(text) = read_ws_text(&mut stream) {
        let Some(message) = profiles::parse_socket_message(&text) else {
            continue;
        };
        match message {
            profiles::SocketMessage::Publish { profile } => {
                hub.route(
                    profiles::Route::PostProfile {
                        body: Some(profile),
                    },
                    Some(&dest),
                );
            }
            profiles::SocketMessage::Sync => {
                let store = hub.store.lock().unwrap();
                let list = ServerEvent::List(profiles::list_of(&profiles::load_profiles(&*store)));
                let _ = write_ws_text(&dest.lock().unwrap(), &list.to_json().to_string());
            }
        }
    }
    hub.remove(&dest);
}

#[derive(Default)]
struct LocalStore {
    entries: std::collections::BTreeMap<String, String>,
}

impl ProfileStore for LocalStore {
    fn get(&self, key: &str) -> Option<String> {
        self.entries.get(key).cloned()
    }

    fn put(&mut self, key: &str, value: String) {
        self.entries.insert(key.to_string(), value);
    }
}

pub fn start() -> String {
    let port = std::env::var("PANDA_WORKER_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(DEFAULT_PORT);
    let url = TcpListener::bind(("127.0.0.1", port))
        .map(spawn_listener)
        .unwrap_or_else(|_| format!("http://127.0.0.1:{port}"));

    storage::set("pandaWorker", &url);

    if let Ok(forced) = std::env::var("PANDA_SERVER") {
        let forced = forced.trim().to_string();
        if forced == "local" {
            storage::set("pandaServer", &url);
            return url;
        }
        if !forced.is_empty() {
            storage::set("pandaServer", &forced);
            return url;
        }
    }

    let should_reset = storage::with_value("pandaServer", |s| {
        s.is_none_or(|s| {
            let s = s.trim();
            s.is_empty()
                || s.starts_with("http://127.0.0.1:")
                || s.starts_with("http://localhost:")
                || s == url
        })
    });
    if should_reset {
        storage::set("pandaServer", super::profiles_client::DEFAULT_SERVER);
    }

    url
}

static LOCAL: std::sync::OnceLock<(String, Arc<Hub<LocalStore>>)> = std::sync::OnceLock::new();
pub(super) fn delete_local_own(server: &str, expected_uid: &str) -> Option<profiles::JsonResponse> {
    let (url, hub) = LOCAL.get()?;
    if server != url {
        return None;
    }
    let uid = storage::get("pandaUid").filter(|id| !id.is_empty() && id == expected_uid);
    Some(hub.route(profiles::Route::DeleteProfile { uid }, None))
}

pub(crate) fn spawn_listener(listener: TcpListener) -> String {
    let url = format!("http://{}", listener.local_addr().expect("bound listener"));
    let hub = Arc::new(Hub::<LocalStore>::default());
    let _ = LOCAL.set((url.clone(), hub.clone()));
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let hub = hub.clone();
            thread::spawn(move || handle_connection(&hub, stream));
        }
    });
    url
}

fn handle_connection<S: ProfileStore>(hub: &Hub<S>, mut stream: TcpStream) {
    let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(2)));
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end;
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(read) => {
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.len() > 64 * 1024 {
                    return;
                }
                if let Some(position) = find_subslice(&buffer, b"\r\n\r\n") {
                    header_end = position + 4;
                    break;
                }
            }
            Err(_) => return,
        }
    }
    let header = String::from_utf8_lossy(&buffer[..header_end]);
    let mut lines = header.lines();
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let mut content_length = 0_usize;
    let mut upgrade = None;
    let mut websocket_key = None;
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            } else if name.eq_ignore_ascii_case("upgrade") {
                upgrade = Some(value.trim().to_string());
            } else if name.eq_ignore_ascii_case("sec-websocket-key") {
                websocket_key = Some(value.trim().to_string());
            }
        }
    }
    if content_length > MAX_BODY {
        return;
    }
    while buffer.len() < header_end + content_length {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => buffer.extend_from_slice(&chunk[..read]),
            Err(_) => break,
        }
    }
    let body = &buffer[header_end..(header_end + content_length).min(buffer.len())];
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));

    let route = route_for(&method, path, query, body, upgrade);
    if matches!(route, profiles::Route::WebSocket) {
        if let Some(key) = websocket_key {
            handle_websocket(hub, stream, key);
            return;
        }
    }
    let response = hub.route(route, None);
    let body_text = if response.status == 204 {
        String::new()
    } else {
        response.body.to_string()
    };
    let mut output = format!(
        "HTTP/1.1 {} {}\r\n",
        response.status,
        status_text(response.status)
    );
    for (name, value) in response.headers {
        output.push_str(&format!("{name}: {value}\r\n"));
    }
    output.push_str(&format!(
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body_text.len()
    ));
    output.push_str(&body_text);
    let _ = stream.write_all(output.as_bytes());
    let _ = stream.flush();
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn query_value(query: &str, name: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        if key == name {
            Some(percent_decode(value))
        } else {
            None
        }
    })
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2])) {
                out.push(high * 16 + low);
                index += 3;
                continue;
            }
        }
        out.push(if bytes[index] == b'+' {
            b' '
        } else {
            bytes[index]
        });
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn route_for(
    method: &str,
    path: &str,
    query: &str,
    body: &[u8],
    upgrade: Option<String>,
) -> profiles::Route {
    if method == "OPTIONS" {
        return profiles::Route::Options { upgrade };
    }
    if matches!(path, "/ws" | "/" | "/profile" | "/profiles")
        && upgrade
            .as_deref()
            .is_some_and(|v| v.eq_ignore_ascii_case("websocket"))
    {
        return profiles::Route::WebSocket;
    }
    match (method, path) {
        ("GET", "/" | "/profiles") => profiles::Route::ListProfiles {
            light: query_value(query, "light").as_deref() == Some("1"),
        },
        ("GET", "/profile") => profiles::Route::GetProfile {
            uid: query_value(query, "uid"),
            name: query_value(query, "name"),
        },
        ("POST", "/profile") => profiles::Route::PostProfile {
            body: serde_json::from_slice::<Value>(body).ok(),
        },
        ("DELETE", "/profile" | "/profile/me") => profiles::Route::DeleteProfile {
            uid: query_value(query, "uid"),
        },
        ("DELETE", "/profiles" | "/") => profiles::Route::ClearProfiles,
        _ => profiles::Route::NotFound,
    }
}

fn status_text(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "Internal Server Error",
    }
}
