use serde::Serialize;
use serde_json::Value;

const ORIGIN: &str = "https://www.youtube.com";

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PlayerCommand {
    pub event: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub func: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel: Option<&'static str>,
}

impl PlayerCommand {
    fn command(func: &'static str, args: Vec<Value>) -> Self {
        Self {
            event: "command",
            func: Some(func),
            args: Some(args),
            id: Some(1),
            channel: Some("widget"),
        }
    }

    fn listening() -> Self {
        Self {
            event: "listening",
            func: None,
            args: None,
            id: Some(1),
            channel: Some("widget"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct PlayerInfo {
    pub player_state: Option<i64>,
    pub duration: Option<f64>,
    pub current_time: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlayerEvent {
    Ready,
    StateChange(i64),
    InfoDelivery(PlayerInfo),
    Error,
    Unknown,
}

impl PlayerEvent {

    pub fn parse(data: &Value) -> Self {
        let value = match data {
            Value::String(text) => match serde_json::from_str::<Value>(text) {
                Ok(value) => value,
                Err(_) => return Self::Unknown,
            },
            other => other.clone(),
        };
        let Some(object) = value.as_object() else {
            return Self::Unknown;
        };
        match object.get("event").and_then(Value::as_str) {
            Some("onReady") => Self::Ready,
            Some("onStateChange") => match object.get("info").and_then(Value::as_i64) {
                Some(state) => Self::StateChange(state),
                None => Self::Unknown,
            },
            Some("infoDelivery") => {
                let info = object.get("info");
                let number = |key: &str| {
                    info.and_then(|v| v.get(key))
                        .and_then(Value::as_f64)
                        .filter(|n| n.is_finite())
                };
                Self::InfoDelivery(PlayerInfo {
                    player_state: info
                        .and_then(|v| v.get("playerState"))
                        .and_then(Value::as_i64),
                    duration: number("duration").filter(|n| *n > 0.0),
                    current_time: number("currentTime"),
                })
            }
            Some("onError") => Self::Error,
            _ => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerCallbacks {
    pub ready: bool,
    pub state: Vec<bool>,
    pub time: Vec<(f64, f64)>,
    pub ended: usize,
    pub errors: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct IframePlayer {
    pub ready: bool,
    pub volume: i64,
    pub pending_seek: f64,
    pub current_id: String,
    pub last_position: f64,
    pub last_duration: f64,
    pub is_playing: bool,
}

impl Default for IframePlayer {
    fn default() -> Self {
        Self {
            ready: false,
            volume: 80,
            pending_seek: 0.0,
            current_id: String::new(),
            last_position: 0.0,
            last_duration: 0.0,
            is_playing: false,
        }
    }
}

impl IframePlayer {
    pub fn new() -> Self {
        Self::default()
    }

    fn set_playing(&mut self, value: bool, callbacks: &mut PlayerCallbacks) {
        if self.is_playing != value {
            self.is_playing = value;
            callbacks.state.push(value);
        }
    }

    pub fn embed_url(video_id: &str) -> String {
        format!(
            "{ORIGIN}/embed/{video_id}?enablejsapi=1&controls=0&playsinline=1&rel=0&modestbranding=1&iv_load_policy=3"
        )
    }

    pub fn load(&mut self, video_id: &str, start_at: f64) -> Vec<PlayerCommand> {
        if video_id.is_empty() {
            return Vec::new();
        }
        if self.current_id == video_id {
            self.pending_seek = start_at;
            if self.ready {
                return vec![
                    PlayerCommand::command("seekTo", vec![json_number(start_at), Value::Bool(true)]),
                    PlayerCommand::command("playVideo", Vec::new()),
                ];
            }
            return vec![PlayerCommand::listening()];
        }
        self.reset();
        self.current_id = video_id.to_string();
        self.pending_seek = start_at;
        self.last_position = start_at;
        self.last_duration = 0.0;
        vec![PlayerCommand::listening()]
    }

    pub fn reset(&mut self) {
        *self = Self {
            volume: self.volume,
            ..Self::default()
        };
    }

    pub fn play(&self) -> Vec<PlayerCommand> {
        vec![PlayerCommand::command("playVideo", Vec::new())]
    }

    pub fn pause(&self) -> Vec<PlayerCommand> {
        vec![PlayerCommand::command("pauseVideo", Vec::new())]
    }

    pub fn toggle(&self) -> Vec<PlayerCommand> {
        if self.is_playing {
            self.pause()
        } else {
            self.play()
        }
    }

    pub fn seek(&mut self, seconds: f64) -> Vec<PlayerCommand> {
        let value = seconds.max(0.0);
        self.last_position = value;
        if self.ready {
            vec![PlayerCommand::command(
                "seekTo",
                vec![json_number(value), Value::Bool(true)],
            )]
        } else {
            self.pending_seek = value;
            Vec::new()
        }
    }

    pub fn set_volume(&mut self, value: f64) -> Vec<PlayerCommand> {
        self.volume = (value.round() as i64).clamp(0, 100);
        if self.ready {
            vec![PlayerCommand::command(
                "setVolume",
                vec![json_number(self.volume as f64)],
            )]
        } else {
            Vec::new()
        }
    }

    pub fn handle_event(
        &mut self,
        data: &Value,
    ) -> (Vec<PlayerCommand>, PlayerCallbacks) {
        let mut callbacks = PlayerCallbacks::default();
        let event = PlayerEvent::parse(data);
        match event {
            PlayerEvent::Ready => {
                self.ready = true;
                let seek = self.pending_seek;
                self.last_position = seek;
                self.pending_seek = 0.0;
                callbacks.ready = true;
                let mut commands = vec![PlayerCommand::command(
                    "setVolume",
                    vec![json_number(self.volume as f64)],
                )];
                commands.push(PlayerCommand::command(
                    "seekTo",
                    vec![json_number(seek), Value::Bool(true)],
                ));
                commands.push(PlayerCommand::command("playVideo", Vec::new()));
                (commands, callbacks)
            }
            PlayerEvent::StateChange(state) => {
                self.set_playing(state == 1, &mut callbacks);
                if state == 0 {
                    callbacks.ended += 1;
                }
                (Vec::new(), callbacks)
            }
            PlayerEvent::InfoDelivery(info) => {
                if let Some(state) = info.player_state {
                    self.set_playing(state == 1, &mut callbacks);
                    if state == 0 {
                        callbacks.ended += 1;
                    }
                }
                if let Some(duration) = info.duration {
                    self.last_duration = duration;
                }
                if let Some(position) = info.current_time {
                    self.last_position = position;
                }
                if self.last_duration > 0.0 {
                    callbacks
                        .time
                        .push((self.last_position, self.last_duration));
                }
                (Vec::new(), callbacks)
            }
            PlayerEvent::Error => {
                callbacks.errors += 1;
                (Vec::new(), callbacks)
            }
            PlayerEvent::Unknown => (Vec::new(), callbacks),
        }
    }
}

fn json_number(value: f64) -> Value {
    serde_json::Number::from_f64(value)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

