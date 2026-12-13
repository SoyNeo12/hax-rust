use crate::content::version;
use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const UPDATE_INTERVAL: Duration = Duration::from_secs(2);
const DOWNLOAD_LABEL: &str = "Descargar App";
const DOWNLOAD_URL: &str = "https://github.com/SoyNeo12/hax-rust/releases/latest";
const JOIN_LABEL: &str = "Unirse a la sala";
const LARGE_IMAGE_KEY: &str = "assets";
const LARGE_IMAGE_TEXT: &str = "PandaRust";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityButton {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityPayload {
    pub details: String,
    pub state: String,
    pub start_timestamp: i64,
    pub large_image_key: String,
    pub large_image_text: String,
    pub instance: bool,
    pub buttons: Vec<ActivityButton>,
}

fn download_button() -> ActivityButton {
    ActivityButton {
        label: DOWNLOAD_LABEL.to_string(),
        url: DOWNLOAD_URL.to_string(),
    }
}

impl ActivityPayload {
    pub fn idle(version: &str, start_timestamp: i64) -> Self {
        Self {
            details: "PandaRust".to_string(),
            state: version.to_string(),
            start_timestamp,
            large_image_key: LARGE_IMAGE_KEY.to_string(),
            large_image_text: LARGE_IMAGE_TEXT.to_string(),
            instance: false,
            buttons: vec![download_button()],
        }
    }

    pub fn in_room(room_name: &str, room_link: &str, version: &str, start_timestamp: i64) -> Self {
        Self {
            details: room_name.to_string(),
            buttons: vec![
                download_button(),
                ActivityButton {
                    label: JOIN_LABEL.to_string(),
                    url: room_link.to_string(),
                },
            ],
            ..Self::idle(version, start_timestamp)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomContext {
    pub in_game_view: bool,
    pub name: String,
    pub link: String,
}

impl RoomContext {
    pub fn has_room(&self) -> bool {
        self.in_game_view && !self.name.is_empty() && !self.link.is_empty()
    }
}

pub fn activity_payload(
    room: Option<&RoomContext>,
    version: &str,
    start_timestamp: i64,
) -> ActivityPayload {
    match room {
        Some(room) if room.has_room() => {
            ActivityPayload::in_room(&room.name, &room.link, version, start_timestamp)
        }
        _ => ActivityPayload::idle(version, start_timestamp),
    }
}

pub struct RpcClient {
    room: Arc<Mutex<RoomContext>>,
    _worker: Interval,
}

impl RpcClient {
    pub fn spawn() -> Self {
        let room = Arc::new(Mutex::new(RoomContext::default()));
        let shared = Arc::clone(&room);
        let started = now_ms();
        let version = version::current().to_string();
        let mut desktop = super::discord_ipc::DesktopPresence::default();
        let mut last: Option<ActivityPayload> = None;

        let worker = Interval::start(UPDATE_INTERVAL, move || {
            let context = shared
                .lock()
                .map(|room| room.clone())
                .unwrap_or_default();
            let payload = activity_payload(Some(&context), &version, started);
            if last.as_ref() != Some(&payload) {
                desktop.update(payload.clone());
                last = Some(payload);
            }
            true
        });

        Self {
            room,
            _worker: worker,
        }
    }

    pub fn set_room(&self, in_game_view: bool, name: &str, link: &str) {
        if let Ok(mut room) = self.room.lock() {
            room.in_game_view = in_game_view;
            if room.name != name {
                name.clone_into(&mut room.name);
            }
            if room.link != link {
                link.clone_into(&mut room.link);
            }
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

struct Interval {
    _lifetime: mpsc::Sender<()>,
}

impl Interval {
    fn start(period: Duration, mut tick: impl FnMut() -> bool + Send + 'static) -> Self {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            let mut deadline = Instant::now() + period;
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                receiver.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                if !tick() {
                    break;
                }
                deadline += period;
                let now = Instant::now();
                if deadline <= now {
                    deadline = now + period;
                }
            }
        });
        Self {
            _lifetime: sender,
        }
    }
}
