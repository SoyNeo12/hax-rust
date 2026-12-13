use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PluginValue {
    String(String),
    Number(f64),
    Bool(bool),
    Null,
}

impl PluginValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(v) => Some(*v),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum PluginVariable {
    Text {
        key: String,
        label: String,
        #[serde(default)]
        default: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
    },
    Textarea {
        key: String,
        label: String,
        #[serde(default)]
        default: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rows: Option<usize>,
    },
    Number {
        key: String,
        label: String,
        #[serde(default)]
        default: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placeholder: Option<String>,
    },
    Range {
        key: String,
        label: String,
        default: f64,
        min: f64,
        max: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        suffix: Option<String>,
    },
    Boolean {
        key: String,
        label: String,
        default: bool,
    },
    Select {
        key: String,
        label: String,
        default: PluginValue,
        options: Vec<SelectOption>,
    },
    Color {
        key: String,
        label: String,
        default: String,
    },
}

impl PluginVariable {
    pub fn key(&self) -> &str {
        match self {
            Self::Text { key, .. }
            | Self::Textarea { key, .. }
            | Self::Number { key, .. }
            | Self::Range { key, .. }
            | Self::Boolean { key, .. }
            | Self::Select { key, .. }
            | Self::Color { key, .. } => key,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectOption {
    pub label: String,
    pub value: PluginValue,
}

pub type PandaRoomTeam = u8;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PandaVec2 {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaRoomPlayer {
    pub id: u32,
    pub name: String,
    pub team: PandaRoomTeam,
    pub admin: bool,
    pub position: Option<PandaVec2>,
    pub input: u32,
    pub avatar: Option<String>,
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kick_velocity: Option<PandaVec2>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaRoomScores {
    pub red: i32,
    pub blue: i32,
    pub time: f64,
    pub score_limit: i32,
    pub time_limit: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaRoomDiscProperties {
    pub x: f64,
    pub y: f64,
    pub xspeed: f64,
    pub yspeed: f64,
    pub xgravity: f64,
    pub ygravity: f64,
    pub radius: f64,
    pub b_coef: f64,
    pub inv_mass: f64,
    pub damping: f64,
    pub color: i64,
    pub c_mask: i64,
    pub c_group: i64,
}

pub type PandaRoomDiscPropertiesInput = BTreeMap<String, f64>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PandaRoomInputFlags {
    pub up: u32,
    pub down: u32,
    pub left: u32,
    pub right: u32,
    pub kick: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaRoomCollisionFlags {
    pub ball: i64,
    pub red: i64,
    pub blue: i64,
    #[serde(rename = "redKO")]
    pub red_ko: i64,
    #[serde(rename = "blueKO")]
    pub blue_ko: i64,
    pub wall: i64,
    pub all: i64,
    pub kick: i64,
    pub score: i64,
    pub c0: i64,
    pub c1: i64,
    pub c2: i64,
    pub c3: i64,
}

pub trait PandaRoomApi {
    fn available(&self) -> bool;
    fn get_player(&self, id: u32) -> Option<PandaRoomPlayer>;
    fn get_player_list(&self) -> Vec<PandaRoomPlayer>;
    fn get_scores(&self) -> Option<PandaRoomScores>;
    fn get_ball_position(&self) -> Option<PandaVec2>;
    fn send_chat(&self, message: &str);
    fn send_announcement(
        &self,
        message: &str,
        target: Option<u32>,
        color: Option<i64>,
        style: &str,
        sound: i32,
    );
    fn set_player_admin(&self, id: u32, admin: bool);
    fn set_player_team(&self, id: u32, team: PandaRoomTeam);
    fn kick_player(&self, id: u32, reason: &str, ban: bool);
    fn start_game(&self);
    fn stop_game(&self);
    fn pause_game(&self, paused: bool);
    fn get_disc_properties(&self, index: usize) -> Option<PandaRoomDiscProperties>;
    fn set_disc_properties(&self, index: usize, properties: &PandaRoomDiscPropertiesInput);
    fn input_flags(&self) -> PandaRoomInputFlags;
    fn collision_flags(&self) -> PandaRoomCollisionFlags;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PandaRoomEvent {
    OnPlayerBallControlStart,
    OnPlayerBallControlEnd,
    OnGameStart,
    OnGameStop,
    OnPlayerJoin,
    OnPlayerLeave,
    OnPlayerChat,
    OnPlayerBallKick,
    OnTeamGoal,
    OnTeamVictory,
    OnGameEnd,
    OnPlayerAdminChange,
    OnPlayerTeamChange,
    OnTeamChange,
    OnPlayerKicked,
    OnPositionsReset,
    OnStadiumChange,
    OnGamePause,
    OnGameUnpause,
    OnKickRateLimitSet,
}

impl PandaRoomEvent {
    pub fn name(self) -> &'static str {
        match self {
            Self::OnPlayerBallControlStart => "onPlayerBallControlStart",
            Self::OnPlayerBallControlEnd => "onPlayerBallControlEnd",
            Self::OnGameStart => "onGameStart",
            Self::OnGameStop => "onGameStop",
            Self::OnPlayerJoin => "onPlayerJoin",
            Self::OnPlayerLeave => "onPlayerLeave",
            Self::OnPlayerChat => "onPlayerChat",
            Self::OnPlayerBallKick => "onPlayerBallKick",
            Self::OnTeamGoal => "onTeamGoal",
            Self::OnTeamVictory => "onTeamVictory",
            Self::OnGameEnd => "onGameEnd",
            Self::OnPlayerAdminChange => "onPlayerAdminChange",
            Self::OnPlayerTeamChange => "onPlayerTeamChange",
            Self::OnTeamChange => "onTeamChange",
            Self::OnPlayerKicked => "onPlayerKicked",
            Self::OnPositionsReset => "onPositionsReset",
            Self::OnStadiumChange => "onStadiumChange",
            Self::OnGamePause => "onGamePause",
            Self::OnGameUnpause => "onGameUnpause",
            Self::OnKickRateLimitSet => "onKickRateLimitSet",
        }
    }

    pub fn is_cancellable(self) -> bool {
        self == Self::OnPlayerChat
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaRoomEventPayload {
    pub name: String,
    pub args: Vec<serde_json::Value>,
}

pub trait PluginContext {
    fn plugin_id(&self) -> &str;
    fn values(&self) -> &BTreeMap<String, PluginValue>;
    fn get(&self, key: &str) -> Option<PluginValue> {
        self.values().get(key).cloned()
    }
    fn set(&mut self, key: String, value: PluginValue);
    fn log(&self, message: &str);
    fn room(&self) -> &dyn PandaRoomApi;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaPlugin {
    pub id: String,
    pub name: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<PluginVariable>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<PandaRoomEvent>,
}

fn default_enabled() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaCustomScript {
    pub id: String,
    pub name: String,
    pub code: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PandaCustomScriptInput {
    #[serde(default)]
    pub name: Option<String>,
    pub code: String,
}

pub trait PandaCustomScriptsApi {
    fn list(&self) -> Vec<PandaCustomScript>;
    fn create(&mut self, input: PandaCustomScriptInput) -> Option<PandaCustomScript>;
    fn update(&mut self, id: &str, patch: PandaCustomScriptInput) -> bool;
    fn remove(&mut self, id: &str) -> bool;
}

pub trait PandaPluginApi {
    fn register(&mut self, plugin: PandaPlugin) -> bool;
    fn unregister(&mut self, id: &str) -> bool;
    fn list(&self) -> Vec<PandaPlugin>;
    fn is_enabled(&self, id: &str) -> bool;
    fn set_enabled(&mut self, id: &str, enabled: bool) -> bool;
    fn get_value(&self, id: &str, key: &str) -> Option<PluginValue>;
    fn set_value(&mut self, id: &str, key: &str, value: PluginValue) -> bool;
    fn get_values(&self, id: &str) -> BTreeMap<String, PluginValue>;
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredPluginState {
    pub enabled: bool,
    #[serde(default)]
    pub values: BTreeMap<String, PluginValue>,
}

pub type StoredState = BTreeMap<String, StoredPluginState>;

