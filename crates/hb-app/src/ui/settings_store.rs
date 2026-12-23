use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::SettingsState;
use crate::content::local_storage as storage;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistentState {
    pub settings: SettingsState,
    pub favorite_rooms: Vec<String>,
    pub favorites_only: bool,
    pub nickname: String,
    pub country: String,
    pub sound_on: bool,
    pub show_fps: bool,
    pub volume: f32,
    pub header_hidden: bool,
}

impl Default for PersistentState {
    fn default() -> Self {
        Self {
            settings: SettingsState::default(),
            favorite_rooms: Vec::new(),
            favorites_only: false,
            nickname: String::new(),
            country: "es".into(),
            sound_on: true,
            show_fps: true,
            volume: 1.0,
            header_hidden: false,
        }
    }
}

const PROFILE_EXTRA_KEYS: &[&str] = &[
    "extrapolation",
    "pandaFakePing",
    "avatar",
    "pandaTag",
    "pandaTagStyle",
    "pandaColCard",
    "pandaFieldBgPreset",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfileSnapshot {
    #[serde(default)]
    pub state: PersistentState,
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

impl ProfileSnapshot {
    pub fn capture(state: PersistentState) -> Self {
        let extra = PROFILE_EXTRA_KEYS
            .iter()
            .filter_map(|key| storage::get(key).map(|value| ((*key).to_string(), value)))
            .collect();
        Self { state, extra }
    }

    pub fn apply(&self) {
        save(&self.state);
        storage::edit(|edit| {
            for key in PROFILE_EXTRA_KEYS {
                edit.remove(key);
            }
            for (key, value) in &self.extra {
                edit.set(key, value.clone());
            }
        });
    }
}

fn get_usize(key: &str, default: usize) -> usize {
    storage::get(key)
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(default)
}

fn get_bool(key: &str, default: bool) -> bool {
    storage::get(key)
        .map(|value| value == "1")
        .unwrap_or(default)
}

fn get_json<T: DeserializeOwned + Default>(key: &str) -> T {
    storage::get(key)
        .and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

const DENSITIES: &[&str] = &["compact", "", "comfy"];
const RASTERS: &[&str] = &[
    "",
    "1024x576",
    "1024x768",
    "1280x720",
    "1280x1024",
    "1440x900",
    "1600x900",
    "1920x1080",
    "2560x1080",
    "2880x960",
];
const CHAT_SIZES: &[&str] = &["", "small", "large", "huge"];
const FONTS: &[&str] = &[
    "",
    "segoe",
    "arial",
    "verdana",
    "tahoma",
    "trebuchet",
    "calibri",
    "roboto",
    "system",
    "georgia",
    "times",
    "palatino",
    "serif",
    "cascadia",
    "consolas",
    "courier",
    "lucida",
    "monospace",
    "impact",
    "comic",
    "cursive",
    "fantasy",
];
const SCALES: &[&str] = &["1", "0.75", "0.5", "0.25"];
fn option(key: &str, options: &[&str], fallback: usize) -> usize {
    storage::get(key)
        .and_then(|v| {
            options
                .iter()
                .position(|&value| value == v)
                .or_else(|| v.parse::<usize>().ok().filter(|&i| i < options.len()))
        })
        .unwrap_or(fallback)
}
fn save_option(edit: &mut storage::Edit, key: &str, options: &[&str], i: usize) {
    match options.get(i).copied() {
        Some(value) if !value.is_empty() => edit.set(key, value),
        _ => edit.remove(key),
    }
}
fn read_bindings(raw: &str) -> Option<[Vec<String>; super::INPUT_ACTIONS.len()]> {
    let values: std::collections::BTreeMap<String, serde_json::Value> =
        serde_json::from_str(raw).ok()?;
    let mut bindings = std::array::from_fn(|_| Vec::new());
    for (code, action) in values {
        if let Some(i) = super::INPUT_ACTIONS
            .iter()
            .position(|&a| Some(a) == action.as_str())
        {
            bindings[i].push(code);
        }
    }
    Some(bindings)
}
fn write_bindings(bindings: &[Vec<String>]) -> String {
    let mut keys = std::collections::BTreeMap::new();
    for (codes, action) in bindings.iter().zip(super::INPUT_ACTIONS) {
        for code in codes {
            keys.insert(code, action);
        }
    }
    serde_json::to_string(&keys).expect("physical key names are strings")
}
fn favorites(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<serde_json::Value>>(raw)
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            v.as_str()
                .map(|s| s.trim_matches(crate::content::plugins::js::whitespace))
        })
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
fn load_array<const N: usize>(key: &str, default: [Vec<String>; N]) -> [Vec<String>; N] {
    storage::get(key)
        .and_then(|value| serde_json::from_str::<Vec<Vec<String>>>(&value).ok())
        .and_then(|list| list.try_into().ok())
        .unwrap_or(default)
}

fn set_bool(edit: &mut storage::Edit, key: &str, value: bool) {
    edit.set(key, if value { "1" } else { "0" });
}

pub fn load() -> PersistentState {
    let default = PersistentState::default();
    let mut state = PersistentState {
        nickname: super::layout::stored_nickname(
            storage::get("player_name").unwrap_or(default.nickname),
        ),
        country: storage::get("pandaCountry").unwrap_or(default.country),
        sound_on: get_bool("sound_main", get_bool("pandaSoundOn", default.sound_on)),
        show_fps: get_bool("pandaShowFps", default.show_fps),
        volume: storage::get("sound_volume")
            .or_else(|| storage::get("pandaVolume"))
            .and_then(|value| value.parse::<f32>().ok())
            .unwrap_or(default.volume),
        header_hidden: get_bool("pandaHeaderHidden", default.header_hidden),
        favorite_rooms: storage::get("pandaFavRooms").map_or_else(Vec::new, |v| favorites(&v)),
        favorites_only: get_bool("pandaFavOnly", false),
        ..default
    };

    let s = &mut state.settings;
    s.viewmode = storage::get("view_mode")
        .and_then(|v| v.parse::<i32>().ok())
        .map_or(s.viewmode, |v| (v.clamp(-1, 7) + 1) as usize);
    s.chat_height = get_usize("chat_height", 160).clamp(66, 400);
    s.chat_focus_height = get_usize("chat_focus_height", 140).clamp(66, 400);
    s.fps_limit = get_usize("fps_limit", s.fps_limit).min(super::FPS_LIMITS.len() - 1);
    s.res_scale = option("resolution_scale", SCALES, s.res_scale);
    s.sound_chat = get_bool("sound_chat", s.sound_chat);
    s.sound_highlight = get_bool("sound_highlight", s.sound_highlight);
    s.sound_crowd = get_bool("sound_crowd", s.sound_crowd);
    s.team_colors = get_bool("team_colors", s.team_colors);
    s.show_indicators = get_bool("show_indicators", s.show_indicators);
    s.show_avatars = get_bool("show_avatars", s.show_avatars);
    s.opt_lines = get_bool("panda-opt-lines", s.opt_lines);
    s.opt_avatars = get_bool("panda-opt-avatars", s.opt_avatars);
    s.opt_disc = get_bool("panda-opt-disc", s.opt_disc);
    s.opt_names = get_bool("panda-opt-names", s.opt_names);
    s.opt_field = get_bool("panda-opt-field", s.opt_field);
    s.opt_straight = get_bool("panda-opt-straight", s.opt_straight);
    s.camera_smooth = get_usize("pandaCameraSmooth", s.camera_smooth).min(3);
    s.low_latency = get_bool("pandaLowLatency", s.low_latency);
    s.ui_motion = get_bool("pandaUiMotion", s.ui_motion);
    s.glass = get_usize("pandaGlass", s.glass).min(3);
    s.density = option("pandaDensity", DENSITIES, s.density);
    s.game_res = option("pandaGameRes", RASTERS, s.game_res);
    s.font = option("pandaFont", FONTS, s.font);
    s.goal_net = get_usize("pandaGoalNet", s.goal_net);
    s.chat_size = option("pandaChatSize", CHAT_SIZES, s.chat_size);
    s.chat_opacity = get_usize("pandaChatOpacity", s.chat_opacity);
    s.chat_compact = get_bool("pandaChatCompact", s.chat_compact);
    s.aura_style = option(
        "pandaAuraStyle",
        &crate::content::settings::aura::AURA_STYLES.map(|pair| pair.0),
        s.aura_style,
    );
    s.ball_3d = get_bool("pandaBall3d", s.ball_3d);
    s.bindings = storage::get("player_keys")
        .as_deref()
        .and_then(read_bindings)
        .unwrap_or_else(|| load_array("pandaBindings", s.bindings.clone()));
    s.location_override = get_json::<Option<usize>>("pandaLocationOverride");
    state
}

pub fn save(state: &PersistentState) {
    storage::edit(|edit| {
        edit.set("player_name", state.nickname.clone());
        edit.set("pandaCountry", state.country.clone());
        set_bool(edit, "sound_main", state.sound_on);
        set_bool(edit, "pandaShowFps", state.show_fps);
        edit.set("sound_volume", state.volume.to_string());
        set_bool(edit, "pandaHeaderHidden", state.header_hidden);
        edit.set(
            "pandaFavRooms",
            serde_json::to_string(&state.favorite_rooms).unwrap_or_else(|_| "[]".into()),
        );
        set_bool(edit, "pandaFavOnly", state.favorites_only);

        let s = &state.settings;
        edit.set("view_mode", (s.viewmode.min(8) as i32 - 1).to_string());
        edit.set("chat_height", s.chat_height.to_string());
        edit.set("chat_focus_height", s.chat_focus_height.to_string());
        edit.set("fps_limit", s.fps_limit.to_string());
        save_option(edit, "resolution_scale", SCALES, s.res_scale);
        set_bool(edit, "sound_chat", s.sound_chat);
        set_bool(edit, "sound_highlight", s.sound_highlight);
        set_bool(edit, "sound_crowd", s.sound_crowd);
        set_bool(edit, "team_colors", s.team_colors);
        set_bool(edit, "show_indicators", s.show_indicators);
        set_bool(edit, "show_avatars", s.show_avatars);
        edit.remove("pandaNativeUnlockHz");
        edit.remove("panda-opt-no-msaa");
        edit.remove("pandaReduceMotion");
        edit.remove("pandaGlass");
        set_bool(edit, "panda-opt-lines", s.opt_lines);
        set_bool(edit, "panda-opt-avatars", s.opt_avatars);
        set_bool(edit, "panda-opt-disc", s.opt_disc);
        set_bool(edit, "panda-opt-names", s.opt_names);
        set_bool(edit, "panda-opt-field", s.opt_field);
        set_bool(edit, "panda-opt-straight", s.opt_straight);
        edit.set("pandaCameraSmooth", s.camera_smooth.to_string());
        set_bool(edit, "pandaLowLatency", s.low_latency);
        set_bool(edit, "pandaUiMotion", s.ui_motion);
        edit.set("pandaGlass", s.glass.to_string());
        save_option(edit, "pandaDensity", DENSITIES, s.density);
        save_option(edit, "pandaGameRes", RASTERS, s.game_res);
        save_option(edit, "pandaFont", FONTS, s.font);
        edit.set("pandaGoalNet", s.goal_net.to_string());
        save_option(edit, "pandaChatSize", CHAT_SIZES, s.chat_size);
        edit.set("pandaChatOpacity", s.chat_opacity.to_string());
        set_bool(edit, "pandaChatCompact", s.chat_compact);
        save_option(
            edit,
            "pandaAuraStyle",
            &crate::content::settings::aura::AURA_STYLES.map(|pair| pair.0),
            s.aura_style,
        );
        set_bool(edit, "pandaBall3d", s.ball_3d);
        edit.remove("pandaBallDesign");
        edit.remove("pandaUseBallImage");
        edit.set("player_keys", write_bindings(&s.bindings));
        if let Some(index) = s.location_override {
            edit.set("pandaLocationOverride", index.to_string());
        } else {
            edit.remove("pandaLocationOverride");
        }
    });
}

pub fn uid() -> String {
    if let Some(uid) = storage::get("pandaUid").filter(|uid| !uid.is_empty()) {
        return uid;
    }
    let mut bytes = [0_u8; 16];
    if getrandom::getrandom(&mut bytes).is_err() {
        return String::new();
    }
    let mut uid = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    storage::edit(|e| {
        if let Some(existing) = e.get("pandaUid").filter(|v| !v.is_empty()) {
            uid = existing.into();
        } else {
            e.set("pandaUid", &uid);
        }
    });
    uid
}

