#![allow(dead_code)]

pub(crate) mod anim;
mod chat;
mod chat_editor;
mod chat_log;
pub use chat_log::ChatLine;
pub(crate) mod countries;
mod emoji_data;
mod flags;
mod font_family;
pub(crate) mod glass;
mod glyphs;
mod image_editor_view;
mod layout;
mod lobby;
pub(crate) mod lyric_layout;
mod music_art;
pub(crate) mod music_view;
pub(crate) mod music_window;
pub(crate) mod paint;
pub(crate) mod plugins_view;
pub(crate) mod replay_export;
mod room_browser;

mod room_panel;

pub(crate) mod screens;

mod settings_view;
mod text_edit;
mod updater_view;
pub(crate) mod bootstrap_view;

use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

pub(crate) fn text_edit_active() -> bool {
    text_edit::active_field().is_some()
}

const LOADER_AUTO: Duration = Duration::from_millis(340);
const LOADER_FADE: Duration = Duration::from_millis(180);
const ROOM_REFRESH_MIN_INTERVAL: Duration = Duration::from_secs(5);

const ROOM_RATE_LIMIT_BACKOFF_BASE_SECS: u64 = 30;
const ROOM_RATE_LIMIT_BACKOFF_MAX_SECS: u64 = 15 * 60;

fn room_refresh_blocked(
    in_flight: bool,
    refresh_allowed_at: Option<Instant>,
    now: Instant,
) -> bool {
    in_flight || refresh_allowed_at.is_some_and(|allowed_at| now < allowed_at)
}

fn room_rate_limit_backoff(retry_count: u32) -> Duration {
    let shift = retry_count.saturating_sub(1).min(5);
    let multiplier = 1_u64 << shift;
    Duration::from_secs(
        ROOM_RATE_LIMIT_BACKOFF_BASE_SECS
            .saturating_mul(multiplier)
            .min(ROOM_RATE_LIMIT_BACKOFF_MAX_SECS),
    )
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn layout_height() -> f32 {
    if cfg!(test) {
        720.0
    } else {
        paint::layout_height()
    }
}

fn layout_width() -> f32 {
    if cfg!(test) {
        1280.0
    } else {
        paint::layout_width()
    }
}

use hb_core::{Game, Input, Stadium, Team};
use hb_net::{CaptchaChallenge, HostOptions, JoinOptions, NetClient, NetError, NetEvent};
use hb_proto::host::MAX_ROOM_PLAYERS;
use hb_proto::{
    ClientMessage, FrameRecord, GeoLocation, HaxballApi, LiveEvent, ProtoError, ReplayData,
    RoomInfo,
    RoomState as ProtoRoomState, TeamColors,
};
use macroquad::prelude::Color;

use crate::captcha::{self, Challenge as CaptchaKind};

use crate::content::image_fit::{ImageFit, ImageKind};
use crate::content::music::controller::MusicController;
use crate::content::plugins::js;
use crate::content::plugins::runtime::PluginsRuntime;
use crate::host::{HostCommand, HostLink, HostNetEvent, HostOut, HostSession};
use crate::recorder::{save_replay, FinishedRecording, Recorder};
use music_view::MusicUiAction;
use plugins_view::PluginsUiAction as PluginAction;
use replay_export::{ReplayExportAction, ReplayExportState};
use theme_editor::ThemeEditorAction;

pub use paint::Ui;

pub(crate) fn release_music_art() {
    music_art::clear();
}

mod profile_actions;
pub(crate) mod scrollbar;
mod settings_store;
pub(crate) use settings_store::uid as profile_uid;
pub mod theme;
mod theme_custom;
mod theme_data;
pub(crate) mod theme_editor;
mod theme_labels;
pub(crate) mod wallpaper;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Loader,
    Unsupported,
    Home,
    Rooms,
    RoomPassword,
    CreateRoom,
    Connecting,
    Disconnected,
    Room,
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
    None,
    Settings,
    PickStadium,
    ChangeLocation,
    KickPlayer,
    PlayerMenu,
    RoomLink,
    Simple,

    JoinInfo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ProfilePanel {
    #[default]
    Closed,
    Delete,
    More,
    Player(usize),
}

fn suspend_match_scene(screen: Screen, dialog: Dialog) -> bool {
    (screen == Screen::Room && dialog == Dialog::None)
        || (dialog == Dialog::Settings && matches!(screen, Screen::Room | Screen::Game))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    None,
    Nickname,
    Chat,
    Token,
    CreateName,
    CreatePass,
    RoomPassword,
    KickReason,
    HeaderLink,
    RoomSearch,
    ProfileSearch,
    FakePing,
    AuthName,
    AuthKey,
    MusicQuery,

    MusicDialog,
    PluginValue,
    PluginScriptName,
    PluginScriptCode,

    ThemeEditorName,

    ThemeEditorValue,
    ReplayFrom,
    ReplayTo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    SoundMain,
    SoundChat,
    SoundHighlight,
    SoundCrowd,
    TeamColors,
    ShowIndicators,
    ShowAvatars,
    ViewMode,
    FpsLimit,
    ResScale,

    OptLines,
    OptAvatars,
    OptDisc,
    OptNames,
    OptField,
    OptStraight,
    CameraSmooth,
    LowLatency,
    Glass,
    Density,
    GameRes,
    Font,
    ChatSize,
    ChatOpacity,
    ChatCompact,
}

pub const INPUT_ACTIONS: [&str; 6] = ["Up", "Down", "Left", "Right", "Kick", "ToggleChat"];

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SettingsState {
    pub tab: usize,
    pub viewmode: usize,
    pub fps_limit: usize,
    pub res_scale: usize,
    pub sound_chat: bool,
    pub sound_highlight: bool,
    pub sound_crowd: bool,
    pub team_colors: bool,
    pub show_indicators: bool,
    pub show_avatars: bool,

    pub opt_lines: bool,
    pub opt_avatars: bool,
    pub opt_disc: bool,
    pub opt_names: bool,
    pub opt_field: bool,
    pub opt_straight: bool,
    pub camera_smooth: usize,
    pub ui_motion: bool,
    pub glass: bool,
    pub density: usize,
    pub game_res: usize,
    pub font: usize,
    pub goal_net: usize,

    pub chat_size: usize,

    pub chat_opacity: usize,

    pub chat_compact: bool,
    pub chat_height: usize,
    pub chat_focus_height: usize,
    pub aura_style: usize,
    pub theme_sub: usize,
    pub bindings: [Vec<String>; INPUT_ACTIONS.len()],
    #[serde(skip)]

    pub press_key: Option<usize>,
    pub location_override: Option<usize>,
}

const FPS_LIMITS: &[(u32, &str)] = &[
    (0, "Unlimited"),
    (30, "30 FPS"),
    (60, "60 FPS"),
    (90, "90 FPS"),
    (120, "120 FPS"),
    (144, "144 FPS"),
    (240, "240 FPS"),
    (360, "360 FPS"),
];
impl SettingsState {
    pub(crate) fn fps_option(&self) -> (u32, &'static str) {
        FPS_LIMITS[self.fps_limit.min(FPS_LIMITS.len() - 1)]
    }

    pub(crate) fn camera_smoothing(&self) -> f64 {
        match self.camera_smooth {
            0 => 1.0,
            1 => 0.02,
            3 => 0.09,
            _ => 0.04,
        }
    }
}

impl Default for SettingsState {
    fn default() -> Self {
        let mut bindings: [Vec<String>; INPUT_ACTIONS.len()] = std::array::from_fn(|_| Vec::new());
        bindings[0] = vec!["ArrowUp".into(), "KeyW".into()];
        bindings[1] = vec!["ArrowDown".into(), "KeyS".into()];
        bindings[2] = vec!["ArrowLeft".into(), "KeyA".into()];
        bindings[3] = vec!["ArrowRight".into(), "KeyD".into()];
        bindings[4] = vec![
            "KeyX".into(),
            "Space".into(),
            "ControlLeft".into(),
            "ControlRight".into(),
            "ShiftLeft".into(),
            "ShiftRight".into(),
            "Numpad0".into(),
        ];
        Self {

            tab: 1,
            viewmode: 0,

            fps_limit: 0,
            res_scale: 0,
            sound_chat: true,
            sound_highlight: true,
            sound_crowd: true,
            team_colors: true,
            show_indicators: true,
            show_avatars: true,
            opt_lines: false,
            opt_avatars: false,
            opt_disc: false,
            opt_names: false,
            opt_field: false,
            opt_straight: false,
            camera_smooth: 2,
            ui_motion: true,
            glass: true,
            density: 1,
            game_res: 0,
            font: 0,
            goal_net: 0,
            chat_size: 0,
            chat_opacity: 100,
            chat_compact: false,
            chat_height: 160,
            chat_focus_height: 140,
            aura_style: 0,
            theme_sub: 0,
            bindings,
            press_key: None,
            location_override: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct RoomState {
    pub name: String,
    pub time_limit: usize,
    pub score_limit: usize,
    pub locked: bool,
    pub listed: bool,
    pub admin: bool,
    pub recording: bool,
    pub link: String,
}

impl Default for RoomState {
    fn default() -> Self {
        Self {
            name: "Room".into(),
            time_limit: 3,
            score_limit: 3,
            locked: false,
            listed: true,
            admin: false,
            recording: false,
            link: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CreateRoomState {
    pub name: String,
    pub password: String,
    pub max_players: usize,
    pub unlisted: bool,
}

impl CreateRoomState {
    fn new(nickname: &str) -> Self {
        Self {
            name: format!("{nickname}'s Room"),
            password: String::new(),

            max_players: 12,
            unlisted: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct KickState {
    pub player: u32,
    pub reason: String,
    pub ban: bool,
}

impl Default for KickState {
    fn default() -> Self {
        Self {
            player: 0,
            reason: String::new(),
            ban: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct SimpleDialogState {
    pub title: String,
    pub content: String,
    pub buttons: Vec<String>,

    pub affirmative: Option<Action>,
    pub primary: Option<Action>,
}

#[derive(Clone, Debug, Default)]
pub struct AuthEditorState {
    pub id: Option<String>,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImageEditorDrag {
    Zoom,
    Pan { last: (f32, f32) },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentTarget {
    Card,
    Name,
}
impl AccentTarget {
    fn key(self) -> &'static str {
        match self {
            Self::Card => "pandaColCard",
            Self::Name => "pandaTag",
        }
    }
    fn off(self) -> &'static str {
        match self {
            Self::Card => "normal",
            Self::Name => "none",
        }
    }
    fn color<'a>(self, s: &'a Shell) -> &'a crate::content::profiles::PandaAccent {
        match self {
            Self::Card => &s.profile_color,
            Self::Name => &s.name_tag,
        }
    }
    fn color_mut(self, s: &mut Shell) -> &mut crate::content::profiles::PandaAccent {
        match self {
            Self::Card => &mut s.profile_color,
            Self::Name => &mut s.name_tag,
        }
    }
}

#[derive(Debug)]
pub struct ImageEditorState {
    pub kind: ImageKind,
    pub fit: ImageFit,
    pub drag: Option<ImageEditorDrag>,
    preview: image_editor_view::Preview,
}

#[derive(Clone, Debug)]
pub struct SelectState {
    pub options: Vec<String>,
    pub actions: Vec<Action>,
    pub selected: usize,
    pub scroll: usize,
    pub rect: macroquad::prelude::Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelArea {
    Team(usize),
    Plugins(plugins_view::Pane),
}

#[derive(Clone, Debug)]
pub enum Action {

    Noop,
    Goto(Screen),
    RefreshRooms,
    SelectRoom(usize),
    JoinSelectedRoom,
    ConfirmJoin,
    RetryCaptcha,
    OpenDialog(Dialog),
    CloseDialog,
    LeaveGame,
    ResetPositions,
    ToggleSound,
    SetVolume(f32),
    ChatResize,
    ChatLog,
    ChatScrollBar(f32),
    ScrollThumb(scrollbar::Model),
    MusicRange {
        volume: bool,
    },
    ToggleFps,
    TogglePlayers,
    ToggleHeader,
    HeaderGo,
    Focus(Focus),
    SendChat,
    CompleteChat(usize),
    ChatCaret(usize),
    ToggleFilter(RoomFilter),

    RoomScrollTo(f32),
    ToggleFavorite(String),
    ToggleFavoritesOnly,
    ProfileSearch,
    ColorMode(AccentTarget, usize),
    PickColor(AccentTarget, bool),
    ColorAngle(AccentTarget),
    BallMode(usize),
    PickBallColor,
    BallColorPreset(usize),
    ProfilePanel(ProfilePanel),
    ConfirmOwnDelete,
    ResetOwnStats,
    ProfileImage {
        banner: bool,
        clear: bool,
    },
    SettingsTab(usize),
    ClearFakePing,
    NewAuthProfile,
    EditAuthProfile(String),
    SaveAuthProfile,
    CancelAuthProfile,
    GenerateEditorAuth,
    ActivateAuthProfile(String),
    DeleteAuthProfile(String),
    ConfirmDeleteAuthProfile(String),
    CopyAuthProfile(String),
    BrowserAuthProfile(String),
    GenerateAuthProfile(String),
    ConfirmGenerateAuthProfile(String),
    ThemeSub(usize),

    SelectTheme(String),

    NewTheme,

    ThemeEditor(ThemeEditorAction),

    SelectWallpaper(usize),

    SelectFieldBg(usize),

    PickAvatar,
    ClearAvatar,
    PickBallTexture,
    ClearBallTexture,
    OpenImageEditor(ImageKind),
    ImageEditorPanStart,
    ImageEditorZoomStart,
    ImageEditorNoop,
    ImageEditorReset,
    ImageEditorCommit,
    PickFieldBg,
    OpenReplayFile,

    ToggleWallpaper,
    ChangeNick,
    CreateRoom,
    ConfirmCreateRoom,
    CancelCreateRoom,
    ToggleUnlisted,
    CreateMaxPlayers(usize),
    SelectStadium(usize),
    ConfirmStadium,
    DeleteStadium,
    LoadStadium,
    ExportStadium,
    SelectLocation(usize),
    ConfirmLocation,
    ClearLocationOverride,
    BeginRebind(usize),
    RemoveBinding(usize, String),
    CancelRebind,
    ToggleSetting(Setting),
    SetSettingIndex(Setting, usize),

    OpenSelect {
        options: Vec<String>,
        actions: Vec<Action>,
        selected: usize,
    },
    SelectOption(usize),
    CloseSelect,
    RoomLeave,
    RoomStart,
    RoomStop,
    RoomPause,
    RoomAuto,
    RoomRand,
    RoomLock,
    RoomResetAll,
    RoomRec,
    RoomLink,
    RoomPickStadium,
    RoomJoinTeam(Team),
    RoomResetTeam(Team),
    RoomKick(u32),
    ConfirmKick,
    ToggleKickBan,
    RoomPlayerMenu(u32),
    RoomRow(u32),
    RoomDrop(Team),
    RoomLimitMenu {
        time: bool,
    },
    WheelRows(WheelArea, usize),
    RoomAdmin(u32),
    RoomSetTimeLimit(usize),
    RoomSetScoreLimit(usize),
    ToggleRoomMenu,
    ReplayToggle,
    ReplayRestart,
    ReplaySpeed(i32),
    ReplayTarget(u32),
    ReplayStep(i64),
    ReplayExport,
    ReplayExportUi(ReplayExportAction),
    Music(MusicUiAction),
    MusicGrip {
        frame: music_window::Frame,
        resize: bool,
    },
    OpenPlugins,
    Plugins(PluginAction),
    ReplayLeave,
    DisconnectedOk,
    RetryRoomEntry,
    SaveDisconnectedReplay,
    CopyRoomLink,
    RoomPasswordConfirm,
    CloseNotice,
    ReadRoomNotice,
    RestartApp,

    UpdaterApply,

    OpenUrl(String),
    Toast(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomFilter {
    Locked,
    Full,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitButton {
    Left,
    Right,

    DragTarget,
    Wheel,
}

#[derive(Clone)]
pub struct Hit {
    pub rect: macroquad::prelude::Rect,
    pub action: Action,

    pub blocker: bool,
    pub button: HitButton,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinStatus {
    Idle,
    Connecting,
    Connected,
    Error(String),
}

enum JoinFailure {
    Gateway(u16),
    PasswordRequired,
    Captcha(CaptchaChallenge),
    Error(String),
}

enum RoomsStatus {
    Idle,
    Loading,
    Ready,
    Error(String),
}

enum RoomsMessage {
    Rooms(Vec<RoomInfo>),
    Error {
        message: String,
        rate_limited: bool,
        retry_after: Option<Duration>,
    },
}

enum RoomsAuxMessage {
    Geo(GeoLocation),
    Notice(String),
}

struct RoomRows {
    indices: Vec<usize>,
    players: u32,
}
struct RoomsState {
    projection: std::cell::OnceCell<RoomRows>,
    viewport: std::cell::Cell<Option<f32>>,
    status: RoomsStatus,
    rooms: Vec<RoomInfo>,
    selected: Option<usize>,
    scroll: f32,

    scroll_target: f32,
    geo: GeoLocation,
    refresh_in_flight: bool,
    refresh_allowed_at: Option<Instant>,
    rate_limit_until: Option<Instant>,
    rate_limit_failures: u32,
    aux_requested: bool,
    receiver: Option<Receiver<RoomsMessage>>,
    aux_receiver: Option<Receiver<RoomsAuxMessage>>,
}

impl Default for RoomsState {
    fn default() -> Self {
        Self {
            projection: Default::default(),
            viewport: Default::default(),
            status: RoomsStatus::Idle,
            rooms: Vec::new(),
            selected: None,
            scroll: 0.0,
            scroll_target: 0.0,
            geo: GeoLocation::default(),
            refresh_in_flight: false,
            refresh_allowed_at: None,
            rate_limit_until: None,
            rate_limit_failures: 0,
            aux_requested: false,
            receiver: None,
            aux_receiver: None,
        }
    }
}

enum NetCommand {
    Chat(u32, String),
    Action(u32, u32, LiveEvent),
    Close,
}

struct LiveJoin {
    status: JoinStatus,
    receiver: Option<Receiver<Result<NetEvent, JoinFailure>>>,
    commands: Option<Sender<NetCommand>>,

    next_action_id: u32,
    clock: hb_proto::timeline::Timeline,
    estimate: Option<(f64, Instant)>,
    projected: Option<Game>,
    rtt_ms: u32,

    ping_history: VecDeque<Option<u32>>,

    password: Option<(String, String)>,
    name: Option<String>,
    desynced: bool,
    sent_typing: bool,
    typing_at: Option<Instant>,
    handicap: u32,
    extrapolation: f64,
}

impl Default for LiveJoin {
    fn default() -> Self {
        Self {
            status: JoinStatus::Idle,
            receiver: None,
            commands: None,
            next_action_id: 1,
            clock: Default::default(),
            estimate: None,
            projected: None,
            rtt_ms: 0,
            ping_history: VecDeque::new(),
            password: None,
            name: None,
            desynced: false,
            sent_typing: false,
            typing_at: None,
            handicap: 0,
            extrapolation: 0.,
        }
    }
}

#[derive(Clone, Debug)]
struct HostLaunch {
    name: String,
    password: Option<String>,
    max_players: usize,
    unlisted: bool,
}

struct HostRuntime {
    session: HostSession,
    link: HostLink,

    clients: BTreeMap<u32, u32>,
    launch: HostLaunch,
    room_id: String,
    token: String,
    last_metadata: Vec<u8>,
}

enum StadiumSource {
    Builtin(&'static str),
    Stored(u64),
}
struct StadiumChoice {
    name: String,
    source: StadiumSource,
}
impl StadiumChoice {
    fn from_meta(m: crate::content::stadium_store::Meta) -> Self {
        Self {
            name: m.name,
            source: StadiumSource::Stored(m.id),
        }
    }
    fn bundled(&self) -> bool {
        matches!(self.source, StadiumSource::Builtin(_))
    }
    fn load(&self) -> Result<Stadium, String> {
        match &self.source {
            StadiumSource::Builtin(_) => Stadium::default_by_name(&self.name).map_err(|e| e.0),
            StadiumSource::Stored(id) => crate::content::stadium_store::load(*id),
        }
    }
    fn export(&self) -> Result<std::borrow::Cow<'_, str>, String> {
        match &self.source {
            StadiumSource::Builtin(text) => Ok((*text).into()),
            StadiumSource::Stored(id) => crate::content::stadium_store::export(*id).map(Into::into),
        }
    }
}

fn kick_message(banned: bool, reason: &str, by: Option<&str>) -> String {
    let mut msg = String::from(if banned {
        "You were banned"
    } else {
        "You were kicked"
    });
    if let Some(name) = by.filter(|s| !s.is_empty()) {
        msg.push_str(" by ");
        msg.push_str(name);
    }
    if !reason.is_empty() {
        msg.push_str(" (");
        msg.push_str(reason);
        msg.push(')');
    }
    msg
}

fn panda_team_id(team: Team) -> i32 {
    match team {
        Team::Spectator => 0,
        Team::Red => 1,
        Team::Blue => 2,
    }
}

fn panda_team_from_id(id: i32) -> Option<Team> {
    match id {
        0 => Some(Team::Spectator),
        1 => Some(Team::Red),
        2 => Some(Team::Blue),
        _ => None,
    }
}

fn panda_player(room: &serde_json::Value, id: u32) -> serde_json::Value {
    room.get("players")
        .and_then(serde_json::Value::as_array)
        .and_then(|players| {
            players
                .iter()
                .find(|player| {
                    player.get("id").and_then(serde_json::Value::as_u64) == Some(id as u64)
                })
                .cloned()
        })
        .unwrap_or(serde_json::Value::Null)
}

fn panda_number(value: &serde_json::Value) -> Option<f64> {
    if value.is_null() {
        return None;
    }
    crate::content::plugins::js::number(value)
}

fn panda_integer(value: &serde_json::Value) -> Option<i32> {
    panda_number(value).map(crate::content::plugins::js::int32_from_f64)
}

fn panda_color_array(value: Option<&serde_json::Value>) -> Vec<i32> {
    let Some(value) = value else {
        return Vec::new();
    };
    match value {
        serde_json::Value::Array(values) => values.iter().map(js::int32).collect(),
        serde_json::Value::String(text) => text
            .encode_utf16()
            .map(|unit| js::int32(&serde_json::Value::String(unit.to_string())))
            .collect(),
        serde_json::Value::Object(map) => {
            let length = map
                .get("length")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
                .min(1024);
            (0..length)
                .map(|index| map.get(&index.to_string()).map_or(0, js::int32))
                .collect()
        }
        _ => Vec::new(),
    }
}

fn parse_fake_ping(raw: &str, limit: i64) -> Option<i32> {
    if raw.trim().is_empty() {
        return None;
    }
    let value = js::number(&serde_json::Value::String(raw.to_string()))?;
    if !value.is_finite() {
        return None;
    }
    let rounded = js::round(value);
    if rounded.is_finite() && rounded >= -(limit as f64) && rounded <= limit as f64 {
        Some(rounded as i32)
    } else {
        None
    }
}

fn load_cached_stats() -> crate::content::profiles::PandaStats {
    let uid = settings_store::uid();
    let mut combined = serde_json::Map::new();
    for key in ["pandaStatsCache", "pandaIndCache"] {
        if let Some(entry) = crate::content::local_storage::get(key)
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|v| v.get(&uid)?.as_object().cloned())
        {
            combined.extend(entry);
        }
    }
    crate::content::profiles::sanitize_stats(&combined.into()).unwrap_or_default()
}

fn panda_signed_bits(bits: u32) -> i64 {
    bits as i32 as i64
}

fn panda_disc_properties(disc: &hb_core::Disc) -> serde_json::Value {
    serde_json::json!({
        "x": disc.pos.x,
        "y": disc.pos.y,
        "xspeed": disc.speed.x,
        "yspeed": disc.speed.y,
        "xgravity": disc.gravity.x,
        "ygravity": disc.gravity.y,
        "radius": disc.radius,
        "bCoeff": disc.b_coef,
        "invMass": disc.inv_mass,
        "damping": disc.damping,
        "color": disc.color.to_wire(),
        "cMask": panda_signed_bits(disc.c_mask.bits()),
        "cGroup": panda_signed_bits(disc.c_group.bits()),
    })
}

fn sanitize_file_name(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|ch| match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => ch,
        })
        .collect();
    let trimmed = sanitized.trim().trim_matches('.');
    if trimmed.is_empty() {
        "stadium".to_string()
    } else {
        trimmed.to_string()
    }
}

mod playback;
pub use playback::ReplayPlayback;

pub struct Shell {
    pub screen: Screen,
    pub dialog: Dialog,
    pub focus: Focus,
    pub game: Option<Game>,
    pub local: Option<u32>,
    pub nickname: String,
    pub country: String,
    input: Input,
    pub sound_on: bool,
    pub show_fps: bool,
    pub quit_requested: bool,
    pub mouse: (f32, f32),
    pub fps: f32,

    pub input_lag_ms: Option<f32>,
    input_lag_ready_at: Option<Instant>,
    background_deferred: u8,
    pub(crate) input_changed_recently: bool,
    pub clock: f32,
    pub settings: SettingsState,

    pub settings_scroll: f32,
    settings_target: f32,
    settings_scroll_limit: std::cell::Cell<f32>,

    pub select: Option<SelectState>,
    pub room: RoomState,
    room_panel: std::cell::RefCell<room_panel::RoomPanel>,
    roster_drag: Option<(u32, (f32, f32))>,
    pub create: CreateRoomState,
    pub room_password: String,
    pub connecting_log: Vec<String>,
    pub disconnected_reason: String,
    pub room_player: Option<u32>,

    pub match_started: bool,
    match_view: crate::render::MatchView,
    render_dt: f64,
    pub kick: KickState,
    pub simple: SimpleDialogState,
    pub notice: Option<String>,

    pub notice_dismissed: Option<String>,

    pub loader_start: Instant,

    pub loader_fade: Option<Instant>,

    pub loader_done: bool,

    pub dialog_started: Instant,
    pub last_dialog: Dialog,

    pub screen_started: Instant,
    pub last_screen: Screen,
    pub room_link: String,

    pub header_hidden: bool,
    pub header_link: String,

    pub header_link_error: Option<f32>,

    pub header_enter_until: Option<f32>,

    pub pending_join_code: Option<String>,
    pub replay_speed: usize,
    pub volume: f32,

    pub volume_drag: bool,
    scroll_capture: Option<scrollbar::Capture>,
    music_range: Option<(macroquad::prelude::Rect, bool)>,

    pub volume_bar: Option<macroquad::prelude::Rect>,

    pub room_scroll_drag: bool,

    pub image_editor: Option<ImageEditorState>,

    pub image_editor_slider: Option<macroquad::prelude::Rect>,

    pub(crate) image_editor_drag_radius: f64,
    pub stadium_selected: Option<usize>,
    pub stadium_scroll: f32,
    stadium_target: f32,
    pub location_selected: Option<usize>,
    pub location_scroll: f32,
    location_target: f32,
    pub token: String,

    headless_token: Option<String>,
    captcha_headless: bool,

    pub captcha_sitekey: String,
    pub captcha_cf_sitekey: Option<String>,

    captcha_receiver: Option<Receiver<Result<String, String>>>,
    captcha_cancel: Option<Sender<()>>,
    captcha_active: bool,
    captcha_error: Option<String>,

    captcha_token_cache: Option<(String, Instant)>,
    pub filter_locked: bool,
    pub filter_full: bool,
    pub filter_empty: bool,

    pub room_search: String,

    pub favorite_rooms: Vec<String>,

    pub favorites_only: bool,
    pub name_tag: crate::content::profiles::PandaAccent,
    pub profile_color: crate::content::profiles::PandaAccent,
    profile_angle_drag: Option<(AccentTarget, macroquad::prelude::Rect)>,
    pub profile_panel: ProfilePanel,
    profile_detail: Option<crate::content::profiles::PandaProfile>,
    pub rank_scroll: f32,
    pub rank_target: f32,
    pub rank_limit: std::cell::Cell<f32>,
    pub profile_search: String,
    pub profile_snapshot: crate::content::profiles_client::ProfileSnapshot,
    pub profiles: crate::content::profiles_client::ProfileClient,

    pub stats: crate::content::profiles::PandaStats,
    observations: crate::content::game_stats::Observations,

    pub fake_ping: Option<i32>,
    pub fake_ping_input: String,

    pub auth_key: Option<crate::content::auth::AuthKey>,

    pub auth_key_error: bool,

    pub auth_key_input: String,

    pub auth_profiles: crate::content::auth::AuthProfiles,

    pub auth_editor: Option<AuthEditorState>,

    pub sfx: crate::content::sfx::SfxPlayer,
    hits: Vec<Hit>,
    stadiums: Vec<StadiumChoice>,
    stadium_index: usize,

    practice_stadium: Option<Stadium>,
    rooms: RoomsState,
    live: LiveJoin,
    host: Option<HostRuntime>,
    pending_host: Option<HostLaunch>,
    last_input_bits: u32,
    online: bool,

    pub replay: Option<ReplayPlayback>,
    pub replay_export: ReplayExportState,

    video_export: Option<crate::video_export::VideoExport>,
    pub music: MusicController,
    music_gesture: Option<music_window::Gesture>,

    music_external_scale: f32,
    pub plugins: PluginsRuntime,

    plugin_prev_players: Vec<u32>,
    plugin_prev_match: bool,

    plugin_prev_ball_control: Vec<u32>,

    plugin_team_history: std::collections::HashMap<u32, i32>,

    pub rpc: Option<crate::content::rpc::RpcClient>,
    pub updater: crate::content::updater::UpdaterState,

    recorder: Option<Recorder>,

    finished_replay: Option<FinishedRecording>,
    chat: chat_log::Log,
    chat_hidden: bool,
    chat_drag: Option<(f32, f32)>,
    camera_chat: Option<(Instant, f32)>,
    chat_editor: chat_editor::Editor,
    toast: Option<(String, f32)>,
    last_frame: Instant,
    accumulator: f64,
    frame_count: u32,
    fps_clock: f32,
}

fn invite_link(id: &str, protected: bool) -> String {
    format!(
        "https://www.haxball.com/play?c={id}{}",
        if protected { "&p=1" } else { "" }
    )
}

impl Shell {
    pub fn new(stadium: Option<Stadium>) -> Self {

        theme::load_saved();
        wallpaper::load_saved();
        crate::content::field_bg::load_saved();
        let mut stadiums: Vec<_> = Stadium::BUILTINS
            .into_iter()
            .chain([("Futsal", Stadium::FUTSAL_JSON5)])
            .map(|(name, source)| StadiumChoice {
                name: name.into(),
                source: StadiumSource::Builtin(source),
            })
            .collect();
        stadiums.extend(
            crate::content::stadium_store::list()
                .into_iter()
                .map(StadiumChoice::from_meta),
        );

        let saved = settings_store::load();
        let saved_nickname = saved.nickname.clone();
        let fake_ping = crate::content::local_storage::get("pandaFakePing")
            .and_then(|value| parse_fake_ping(&value, 99_999_999));
        let fake_ping_input = fake_ping.map(|value| value.to_string()).unwrap_or_default();
        let auth_profiles = crate::content::auth::ensure_profiles(&saved_nickname);
        let nickname = auth_profiles
            .active_profile()
            .map(|profile| profile.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or(saved_nickname);
        let (auth_key, auth_key_error) = match auth_profiles.active_profile() {
            Some(profile) => match crate::content::auth::validate(&profile.key) {
                Ok(key) => {
                    let _ = crate::content::auth::save(key.as_str());
                    (Some(key), false)
                }
                Err(_) => (None, true),
            },
            None => match crate::content::auth::load() {
                Ok(key) => (key, false),
                Err(_) => (None, true),
            },
        };
        let stats = load_cached_stats();
        let mut shell = Self {
            screen: Screen::Home,
            dialog: Dialog::None,
            focus: Focus::Nickname,
            game: None,
            local: None,
            nickname: nickname.clone(),
            country: saved.country.clone(),
            input: Input::default(),
            sound_on: saved.sound_on,
            show_fps: saved.show_fps,
            quit_requested: false,
            mouse: (0.0, 0.0),
            fps: 0.,
            input_lag_ms: None,
            input_lag_ready_at: None,
            background_deferred: 0,
            input_changed_recently: false,
            clock: 0.0,
            settings: saved.settings.clone(),
            settings_scroll: 0.0,
            settings_target: 0.,
            settings_scroll_limit: Default::default(),
            select: None,
            room: RoomState::default(),
            room_panel: Default::default(),
            roster_drag: None,
            create: CreateRoomState::new(&nickname),
            room_password: String::new(),
            connecting_log: Vec::new(),
            disconnected_reason: String::new(),
            room_player: None,
            match_started: false,
            match_view: Default::default(),
            render_dt: 1. / 60.,
            kick: KickState::default(),
            simple: SimpleDialogState::default(),
            notice: None,
            notice_dismissed: None,
            loader_start: Instant::now(),
            loader_fade: None,
            loader_done: false,
            dialog_started: Instant::now(),
            last_dialog: Dialog::None,
            screen_started: Instant::now(),
            last_screen: Screen::Home,
            room_link: String::new(),
            header_hidden: saved.header_hidden,
            header_link: String::new(),
            header_link_error: None,
            header_enter_until: None,
            pending_join_code: None,
            replay_speed: 2,
            volume: saved.volume,
            volume_drag: false,
            music_range: None,
            scroll_capture: None,
            room_scroll_drag: false,
            volume_bar: None,
            image_editor: None,
            image_editor_slider: None,
            image_editor_drag_radius: 96.0,
            stadium_selected: None,
            stadium_scroll: 0.0,
            stadium_target: 0.,
            location_selected: None,
            location_scroll: 0.0,
            location_target: 0.,
            token: String::new(),
            headless_token: crate::content::local_storage::get("pandaHeadlessToken")
                .filter(|token| !token.is_empty()),
            captcha_headless: false,
            captcha_sitekey: String::new(),
            captcha_cf_sitekey: None,
            captcha_receiver: None,
            captcha_cancel: None,
            captcha_active: false,
            captcha_error: None,
            captcha_token_cache: None,
            filter_locked: true,
            filter_full: true,
            filter_empty: true,
            room_search: String::new(),
            favorite_rooms: saved.favorite_rooms.clone(),
            favorites_only: saved.favorites_only,
            profile_color: settings_view::load_color(AccentTarget::Card),
            name_tag: settings_view::load_color(AccentTarget::Name),
            profile_angle_drag: None,
            profile_panel: Default::default(),
            profile_detail: None,
            rank_scroll: 0.,
            rank_target: 0.,
            rank_limit: Default::default(),
            profile_search: String::new(),
            profile_snapshot: crate::content::profiles_client::ProfileSnapshot::default(),
            profiles: crate::content::profiles_client::ProfileClient::default(),
            stats,
            observations: Default::default(),
            fake_ping,
            fake_ping_input,
            auth_key,
            auth_key_error,
            auth_key_input: String::new(),
            auth_profiles,
            auth_editor: None,
            sfx: crate::content::sfx::SfxPlayer::new(),
            hits: Vec::new(),
            stadium_index: 0,
            practice_stadium: stadium,
            stadiums,
            rooms: RoomsState::default(),
            live: LiveJoin::default(),
            host: None,
            pending_host: None,
            last_input_bits: 0,
            online: false,
            replay: None,
            replay_export: ReplayExportState::default(),
            video_export: None,
            music: MusicController::default(),
            music_gesture: None,
            music_external_scale: 1.0,
            plugins: PluginsRuntime::default(),
            plugin_prev_players: Vec::new(),
            plugin_prev_match: false,
            plugin_prev_ball_control: Vec::new(),
            plugin_team_history: std::collections::HashMap::new(),
            rpc: None,
            updater: crate::content::updater::UpdaterState::default(),
            recorder: None,
            finished_replay: None,
            chat: Default::default(),
            chat_hidden: false,
            chat_drag: None,
            camera_chat: None,
            chat_editor: Default::default(),
            toast: None,
            last_frame: Instant::now(),
            accumulator: 0.0,
            frame_count: 0,
            fps_clock: 0.0,
        };
        shell.push_notice("Welcome to PandaRust.");
        shell
    }

    pub fn start_rpc(&mut self) {
        if self.rpc.is_none() {
            self.rpc = Some(crate::content::rpc::RpcClient::spawn());
        }
    }

    pub fn start_on_practice(mut self) -> Self {
        self.start_practice();
        self
    }

    pub fn open_game(mut self, game: Game) -> Self {
        self.leave_online();
        self.local = game.players.first().map(|player| player.id);
        self.game = Some(game);
        self.sync_room();
        self.screen = Screen::Game;
        self.dialog = Dialog::None;
        self.focus = Focus::None;
        self.push_controls();
        self.push_notice("Press Escape to open the menu.");
        self
    }

    pub fn open_replay(mut self, replay: ReplayData) -> Self {
        self.install_replay(replay);
        self
    }
    fn install_replay(&mut self, replay: ReplayData) {
        self.leave_online();
        self.video_export = None;
        self.replay_export = Default::default();
        self.chat.clear();
        let game = crate::sim::game_from_room(&replay.room);
        let total = replay.total_frames;
        self.match_started = game.is_running();
        self.match_view = Default::default();
        self.game = Some(game);
        self.local = None;
        self.online = false;
        self.reset_match_chat();
        self.reset_timing();
        self.live.projected = None;
        self.room.name = replay.room.name.clone().unwrap_or_default();
        self.room.link.clear();
        self.sync_room();
        self.replay = Some(ReplayPlayback::new(replay));
        self.screen = if self.match_started {
            Screen::Game
        } else {
            Screen::Room
        };
        self.dialog = Dialog::None;
        self.focus = Focus::None;
        self.input = Input::default();
        self.last_frame = Instant::now();
        self.accumulator = 0.0;
        self.push_controls();
        self.push_notice(format!(
            "Replay loaded ({total} frames). Space to pause, arrow keys to seek, +/- to change speed."
        ));
    }

    pub fn open_replay_file(&mut self, path: &std::path::Path) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.toast(format!("No se pudo leer la repetición: {error}"));
                return;
            }
        };
        let replay = match hb_proto::decode_replay(&bytes) {
            Ok(replay) => replay,
            Err(error) => {
                self.toast(format!("Repetición inválida: {error}"));
                return;
            }
        };
        music_art::clear();
        self.install_replay(replay);
    }

    pub fn replay_toggle(&mut self) {
        let Some(playback) = &self.replay else {
            return;
        };
        let finished = playback.frame >= playback.replay.total_frames;
        if finished {
            self.replay_restart();
            if let Some(p) = &mut self.replay {
                p.paused = false;
            }
            return;
        }
        if let Some(playback) = &mut self.replay {
            playback.paused = !playback.paused;
        }
    }

    fn replay_export_action(&mut self, action: ReplayExportAction) {
        use ReplayExportAction::*;
        if self.replay_export.busy && !matches!(action, Cancel) {
            return;
        }
        self.commit_export_time();
        let state = &mut self.replay_export;
        let max = self
            .replay
            .as_ref()
            .map(|playback| f64::from(playback.replay.total_frames) / 60.0)
            .unwrap_or(0.0);
        match action {
            Cancel => {
                state.visible = false;
                if state.busy {
                    if self.video_export.take().is_some() {
                        if let Some(p) = &mut self.replay {
                            p.resume_wall_clock();
                        }
                    }
                    state.busy = false;
                    state.progress = -1.;
                    self.toast("Exportación cancelada");
                }
            }
            EditFrom | EditTo if state.range == 1 => {
                let from = matches!(action, EditFrom);
                state.begin_time(from);
                self.focus = if from {
                    Focus::ReplayFrom
                } else {
                    Focus::ReplayTo
                };
                return;
            }
            EditFrom | EditTo => return,
            Start | Progress(_) => {}
            Format(value) if value < replay_export::FORMATS.len() => state.format = value,
            Resolution(value) if value < replay_export::RESOLUTIONS.len() => {
                state.resolution = value
            }
            Fps(value) if value < replay_export::FPS.len() => state.fps = value,
            Range(value) if value < replay_export::RANGES.len() => state.range = value,
            From(value) => {
                state.from = value.clamp(0.0, max);
                state.focus = replay_export::ReplayExportFocus::From;
            }
            To(value) => {
                state.to = value.clamp(0., max);
                state.focus = replay_export::ReplayExportFocus::To;
            }
            Format(_) | Resolution(_) | Fps(_) | Range(_) => {}
        }
        if !matches!(action, Cancel | Start | Progress(_)) {
            self.replay_export.save_options();
        }
    }

    fn commit_export_time(&mut self) {
        self.replay_export.commit_time();
        if matches!(self.focus, Focus::ReplayFrom | Focus::ReplayTo) {
            self.focus = Focus::None;
        }
    }

    pub fn update_video_export(&mut self, ui: &Ui) {
        let Some(mut job) = self.video_export.take() else {
            return;
        };
        match job.pump(ui, &self.settings) {
            Ok(false) => {
                self.replay_export.progress = job.progress();
                self.video_export = Some(job);
            }
            Ok(true) => {
                let path = job.path().to_path_buf();
                self.replay_export.progress = 1.0;
                self.replay_export.busy = false;
                if let Some(p) = &mut self.replay {
                    p.resume_wall_clock();
                }
                self.toast(format!("Vídeo exportado en {}", path.display()));
            }
            Err(error) => {
                self.replay_export.busy = false;
                self.replay_export.progress = -1.0;
                if let Some(p) = &mut self.replay {
                    p.resume_wall_clock();
                }
                self.toast(format!("No se pudo exportar el vídeo: {error}"));
            }
        }
    }

    pub fn replay_seek(&mut self, delta: i64) {
        let Some(playback) = &self.replay else {
            return;
        };
        let target =
            (playback.frame as i64 + delta).clamp(0, playback.replay.total_frames as i64) as u32;
        self.replay_to(target);
    }

    pub fn replay_restart(&mut self) {
        self.replay_to(0);
    }

    pub fn replay_change_speed(&mut self, delta: i32) {
        let Some(playback) = &mut self.replay else {
            return;
        };
        playback.change_speed(delta);
        let speed = playback.speed;
        self.toast(format!("Replay speed {speed:.2}x"));
    }

    fn replay_to(&mut self, target: u32) {
        let Some(playback) = &mut self.replay else {
            return;
        };
        if let Some(game) = self.game.as_mut() {
            playback.seek(game, target);
        }
        self.sync_room();
        self.screen = if self.match_started {
            Screen::Game
        } else {
            Screen::Room
        };
        self.live.projected = None;
        self.match_view = Default::default();
    }

    pub fn replay_step(&mut self, delta: i64) {
        if let Some(playback) = &self.replay {
            if !playback.paused {
                return;
            }
        } else {
            return;
        }
        self.replay_seek(delta);
    }

    pub fn stadium_name(&self) -> &str {
        self.stadiums
            .get(self.stadium_index)
            .map(|choice| choice.name.as_str())
            .unwrap_or("Classic")
    }

    pub fn stadium_options(&self) -> Vec<(String, bool)> {
        self.stadiums
            .iter()
            .map(|choice| (choice.name.clone(), choice.bundled()))
            .collect()
    }

    pub fn current_stadium_index(&self) -> usize {
        self.stadium_index
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), 2.5));
    }

    pub(crate) fn image_editor_fit(&self) -> Option<(ImageKind, ImageFit)> {
        self.image_editor.as_ref().map(|editor| (editor.kind, editor.fit))
    }

    pub(crate) fn image_editor_preview_pixels(&self) -> Option<image::RgbaImage> {
        self.image_editor.as_ref().map(|editor| editor.preview.pixels(editor.fit))
    }

    pub fn open_image_editor(&mut self, kind: ImageKind) {
        let (image_key, _, _, _) = kind.keys();
        let Some(uri) = crate::content::local_storage::get(image_key) else {
            self.toast("Primero sube una imagen para ajustarla.");
            return;
        };
        if !self.edit_image(kind, &uri) {
            self.toast("La imagen guardada no se puede abrir.");
        }
    }

    pub(crate) fn edit_image(&mut self, kind: ImageKind, uri: &str) -> bool {
        let Some(preview) = image_editor_view::Preview::decode(uri) else {
            return false;
        };
        self.image_editor = Some(ImageEditorState {
            kind,
            fit: ImageFit::load(kind),
            drag: None,
            preview,
        });
        true
    }

    pub fn commit_image_editor(&mut self) {
        if let Some(editor) = self.image_editor.take() {
            editor.fit.clamped().save(editor.kind);
        }
    }

    fn pick_and_set_image(&mut self, kind: ImageKind, error: &str) {
        let Some(path) = crate::platform::pick_image() else {
            return;
        };
        if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value.eq_ignore_ascii_case("gif"))
        {
            self.toast("Solo se admiten imágenes estáticas (PNG/JPG/WebP).");
            return;
        }
        if !crate::content::image_data::read_data_uri(&path)
            .is_some_and(|uri| self.install_image(kind, uri))
        {
            self.toast(error);
        }
    }

    fn install_image(&mut self, kind: ImageKind, uri: String) -> bool {
        if !self.edit_image(kind, &uri) {
            return false;
        }
        let (key, _, _, _) = kind.keys();
        crate::content::local_storage::edit(|edit| edit.set(key, uri));
        if kind == ImageKind::Ball {
            crate::content::ball_style::BallMode::Image.save();
        }
        true
    }

    pub fn push_notice(&mut self, text: impl Into<String>) {
        self.push_chat(text, theme::get().NOTICE);
    }

    fn push_controls(&mut self) {
        self.push_line(
            "Controls:\nMove: WASD or Arrows\nKick: X, Space, Ctrl, Shift, Numpad 0\nView: Numbers 1 to 4",
            theme::get().TEXT, chat::Kind::Controls,
        );
    }

    pub fn push_chat(&mut self, text: impl Into<String>, color: Color) {
        self.push_line(text, color, chat::Kind::Normal);
    }
    fn push_line(&mut self, text: impl Into<String>, color: Color, kind: chat::Kind) {
        let hovered = matches!(
            self.pointed_left(),
            Some(Action::ChatLog | Action::ChatScrollBar(_))
        );
        self.chat.push(text.into(), kind, color, hovered);
    }

    fn handle_chat_command(&mut self, raw: &str) -> bool {
        if !raw.starts_with('/') {
            return false;
        }
        if raw.len() == 1 {
            return true;
        }
        let parts: Vec<&str> = raw[1..]
            .split(' ')
            .filter(|part| !part.is_empty())
            .collect();
        let command = parts.first().copied().unwrap_or("");
        match command {
            "avatar" => {
                if parts.len() == 2 {
                    self.set_local_avatar(Some(parts[1].to_string()));
                    self.toast("Avatar establecido");
                }
            }
            "checksum" => {
                if let Some(game) = &self.game {
                    let stadium = &game.stadium;
                    let name = &stadium.name;
                    let line = if stadium.builtin_id.is_some() {
                        format!("Current stadium is original: \"{name}\"")
                    } else {
                        let hash = hb_proto::replay::stadium_checksum(stadium);
                        format!("Stadium: \"{name}\" (checksum: {hash:08X})")
                    };
                    self.push_notice(line);
                }
            }
            "clear_avatar" => {
                self.set_local_avatar(None);
                self.toast("Avatar borrado");
            }
            "clear_bans" => {
                if let Some(host) = &mut self.host {
                    let _ = host.link.commands.send(HostCommand::ClearBans);
                    self.toast("Se borraron todos los baneos");
                } else {
                    self.toast("Solo el anfitrión puede borrar los baneos");
                }
            }
            "clear_password" => {
                if self.host.is_some() {
                    self.set_room_password(None);
                    self.toast("Contraseña borrada");
                } else {
                    self.toast("Solo el anfitrión puede cambiar la contraseña");
                }
            }
            "colors" => {
                let result = self.apply_colors_command(&parts);
                if let Err(error) = result {
                    self.toast(error);
                }
            }
            "extrapolation" => {
                if parts.len() == 2 {
                    match parts[1].parse::<i32>() {
                        Ok(value) if (-200..=1000).contains(&value) => {
                            self.live.extrapolation = f64::from(value) * 0.06;
                            crate::content::local_storage::set("extrapolation", value.to_string());
                            self.toast(format!("Extrapolation set to {value} msec"));
                        }
                        _ => self.toast(
                            "La extrapolación debe ser un valor entre -200 y 1000 milisegundos",
                        ),
                    }
                } else {
                    self.toast("La extrapolación requiere un valor en milisegundos.");
                }
            }
            "handicap" => {
                if parts.len() == 2 {
                    match parts[1].parse::<i32>() {
                        Ok(value) if (0..=300).contains(&value) => {
                            self.live.handicap = (f64::from(value) * 0.06) as u32;
                            self.toast(format!("Desventaja de ping establecida en {value} ms"));
                        }
                        _ => self
                            .toast("La desventaja de ping debe ser un valor entre 0 y 300 milisegundos"),
                    }
                } else {
                    self.toast("La desventaja de ping requiere un valor en milisegundos.");
                }
            }
            "kick_ratelimit" => {
                if parts.len() < 4 {
                    self.toast("Uso: /kick_ratelimit <min> <rate> <burst>");
                } else {
                    let values: Vec<Option<i32>> =
                        parts[1..4].iter().map(|value| value.parse().ok()).collect();
                    if values.iter().any(Option::is_none) {
                        self.toast("Argumentos inválidos");
                    } else {
                        let [Some(min), Some(rate), Some(max)] = [values[0], values[1], values[2]]
                        else {
                            self.toast("Argumentos inválidos");
                            return true;
                        };
                        self.room_event(LiveEvent::KickRate { min, rate, max }, 0, false);
                    }
                }
            }
            "recaptcha" => {
                if self.host.is_none() {
                    self.toast("Solo el anfitrión puede cambiar el modo de recaptcha");
                } else if parts.len() == 2 && matches!(parts[1], "on" | "off") {
                    let enabled = parts[1] == "on";
                    crate::content::local_storage::set("pandaRoomRecaptcha", enabled.to_string());
                    self.toast(format!(
                        "Recaptcha de ingreso a la sala {}",
                        if enabled { "activado" } else { "desactivado" }
                    ));
                } else {
                    self.toast("Uso: /recaptcha <on|off>");
                }
            }
            "set_password" => {
                if self.host.is_none() {
                    self.toast("Solo el anfitrión puede cambiar la contraseña");
                } else if parts.len() == 2 {
                    self.set_room_password(Some(parts[1].to_string()));
                    self.toast("Contraseña establecida");
                }
            }
            "store" => {
                if let Some(stadium) = self.game.as_ref().map(|game| &game.stadium) {
                    if stadium.builtin_id.is_some() {
                        self.toast("No se puede guardar un estadio predeterminado.");
                    } else {
                        match crate::content::stadium_store::add(stadium) {
                            Ok(record) => {
                                if !self.stadiums.iter().any(|s| matches!(s.source, StadiumSource::Stored(id) if id == record.id)) {
                                    self.stadiums.push(StadiumChoice::from_meta(record));
                                }
                                self.toast("Estadio guardado");
                            }
                            Err(_) => self.toast("No se pudo guardar el estadio"),
                        }
                    }
                }
            }
            _ => self.toast(format!("Comando no reconocido: \"{command}\"")),
        }
        true
    }

    fn set_local_avatar(&mut self, avatar: Option<String>) {
        if let Some(v) = &avatar {
            crate::content::local_storage::set("avatar", v.clone());
        } else {
            crate::content::local_storage::remove("avatar");
        }
        let Some(id) = self.local else { return };
        self.room_event(LiveEvent::PlayerCountry { country: avatar }, id, false);
    }

    fn set_room_password(&mut self, password: Option<String>) {
        let mut link = None;
        if let Some(host) = &mut self.host {
            host.launch.password = password.clone();
            host.session.password = password.clone();
            let _ = host.link.commands.send(HostCommand::SetPassword(password));
            if !host.room_id.is_empty() {
                link = Some((host.room_id.clone(), host.launch.password.is_some()));
            }
        }
        if let Some((id, protected)) = link {
            self.room.link = invite_link(&id, protected);
        }
        self.refresh_host_metadata();
    }

    fn apply_colors_command(&mut self, parts: &[&str]) -> Result<(), String> {
        if parts.len() < 3 {
            return Err("Not enough arguments".to_string());
        }
        if parts.len() > 7 {
            return Err("Too many arguments".to_string());
        }
        let team = match parts[1] {
            "red" => Team::Red,
            "blue" => Team::Blue,
            _ => return Err("First argument must be either \"red\" or \"blue\"".to_string()),
        };
        let (angle, text, colors) = if parts[2] == "clear" {
            (0, 0xffffff, Vec::new())
        } else {
            let angle = parts[2]
                .parse::<f64>()
                .map_err(|_| "Invalid arguments".to_string())?;
            let angle = (256.0 * angle / 360.0) as i64;
            let parse_hex = |raw: &str| -> Result<i32, String> {
                i32::from_str_radix(raw.trim_start_matches("0x"), 16)
                    .map_err(|_| "Invalid arguments".to_string())
            };
            let text = parse_hex(parts[3])?;
            let colors = parts[4..]
                .iter()
                .map(|raw| parse_hex(raw))
                .collect::<Result<Vec<i32>, String>>()?;
            (angle, text, colors)
        };
        self.room_event(
            LiveEvent::TeamColors {
                team,
                colors: TeamColors {
                    angle: angle.rem_euclid(256) as u8,
                    text,
                    colors,
                },
            },
            0,
            false,
        );
        Ok(())
    }

    fn play_sfx(&mut self, effect: crate::content::sfx::Sfx) {
        if self.sound_on && self.volume > 0.0 {
            self.sfx.set_volume(self.volume);
            self.sfx.play(effect);
        }
    }

    fn send_chat_message(&mut self, message: String) {
        if message.is_empty() {
            return;
        }
        if self.handle_chat_command(&message) {
            return;
        }
        if (self.host.is_some() || !self.online)
            && !self.allow_chat(self.local.unwrap_or(0), &message)
        {
            return;
        }
        if self.host.is_some() {

            self.host_schedule(LiveEvent::PlayerChat { message }, 0, false);
        } else if self.online {

            let action_id = self.live.next_action_id;
            let sent = self.live.commands.as_ref().is_some_and(|commands| {
                commands
                    .send(NetCommand::Chat(action_id, message.clone()))
                    .is_ok()
            });
            if sent {
                self.live.next_action_id = action_id.wrapping_add(1);
            }
        } else {
            let name = self.nickname.clone();
            self.player_chat(&name, &message);
        }
    }

    pub fn start_practice(&mut self) {
        let stadium = match self.practice_stadium.take() {
            Some(s) => s,
            None => match self.stadiums[self.stadium_index].load() {
                Ok(s) => s,
                Err(e) => {
                    self.toast(e);
                    return;
                }
            },
        };
        let name = stadium.name.clone();
        self.leave_online();
        self.replay = None;
        self.video_export = None;
        self.replay_export = Default::default();
        let mut game = Game::new(stadium);
        let local = game.add_player(self.nickname.clone(), Team::Red);
        game.add_player("Rival", Team::Blue);
        self.game = Some(game);
        self.local = local;
        self.sync_room();
        self.online = false;
        self.screen = Screen::Game;
        self.dialog = Dialog::None;
        self.focus = Focus::None;
        self.match_started = true;
        self.last_input_bits = 0;
        self.input = Input::default();
        self.reset_match_chat();
        self.chat.clear();
        self.push_controls();
        self.push_notice(format!("Practice stadium: {name}"));
        self.push_notice("Press Escape to open the menu.");
        self.last_frame = Instant::now();
        self.accumulator = 0.0;
    }

    fn plugin_host_game(&self) -> Option<&Game> {
        self.host.as_ref().filter(|host| !host.room_id.is_empty())?;
        self.game.as_ref()
    }

    fn publish_plugin_room(&mut self) {
        let room = self.plugin_room_snapshot();
        self.plugins.set_room(&room);
    }

    fn plugin_room_snapshot(&self) -> serde_json::Value {
        let Some(game) = self.plugin_host_game() else {
            return serde_json::json!({ "isHost": false, "available": false });
        };
        let players: Vec<_> = game
            .players
            .iter()
            .map(|player| {
                serde_json::json!({
                    "id": player.id,
                    "name": player.name,
                    "team": panda_team_id(player.team),
                    "admin": player.is_admin,
                    "position": game.discs.get(player.disc).map(|disc| serde_json::json!({
                        "x": disc.pos.x, "y": disc.pos.y,
                    })),
                    "input": player.input.bits(),
                    "avatar": player.host_avatar.as_ref().or(player.avatar.as_ref()),
                    "country": player.country.clone().or_else(|| {
                        (player.id == self.local.unwrap_or(u32::MAX)).then(|| self.country.clone())
                    }),
                })
            })
            .collect();

        let mut player_discs = serde_json::Map::new();
        for player in &game.players {
            let properties = game
                .discs
                .get(player.disc)
                .map(panda_disc_properties)
                .unwrap_or(serde_json::Value::Null);
            player_discs.insert(player.id.to_string(), properties);
        }
        let discs: Vec<_> = game.discs.iter().map(panda_disc_properties).collect();
        serde_json::json!({
            "isHost": true,
            "available": true,
            "players": players,
            "playerDiscs": player_discs,
            "discs": discs,
            "scores": {
                "red": game.score_red,
                "blue": game.score_blue,
                "time": game.time,
                "scoreLimit": game.score_limit,
                "timeLimit": game.time_limit_minutes,
            },
            "ball": game.discs.get(game.ball).map(|disc| serde_json::json!({
                "x": disc.pos.x, "y": disc.pos.y,
            })),
            "InputFlags": {
                "up": 1, "down": 2, "left": 4, "right": 8, "kick": 16
            },
            "CollisionFlags": {
                "ball": 1, "red": 2, "blue": 4, "redKO": 8, "blueKO": 16,
                "wall": 32, "all": 63, "kick": 64, "score": 128,
                "c0": 268435456i64, "c1": 536870912i64,
                "c2": 1073741824i64, "c3": -2147483648i64,
            },
        })
    }

    fn poll_plugin_events(&mut self) {
        let Some(game) = self.plugin_host_game() else {
            return;
        };
        let match_started = self.match_started;
        let player_ids = game.players.iter().map(|p| p.id);

        let ball = game.discs.get(game.ball).filter(|ball| {
            game.is_running() && ball.c_group.0 & hb_core::CollisionFlag::KICK.0 != 0
        });
        let holders = game.players.iter().filter_map(|p| {
            let ball = ball?;
            let disc = game.discs.get(p.disc)?;
            let gap = (ball.pos.x - disc.pos.x).hypot(ball.pos.y - disc.pos.y)
                - ball.radius
                - disc.radius;
            let limit = if self.plugin_prev_ball_control.contains(&p.id) {
                12.0
            } else {
                4.0
            };
            (gap < limit).then_some(p.id)
        });

        if match_started == self.plugin_prev_match
            && player_ids
                .clone()
                .eq(self.plugin_prev_players.iter().copied())
            && holders
                .clone()
                .eq(self.plugin_prev_ball_control.iter().copied())
        {
            return;
        }
        let players: Vec<_> = player_ids.collect();
        let controlling: Vec<_> = holders.collect();
        let room = self.plugin_room_snapshot();

        if match_started && !self.plugin_prev_match {
            self.plugins
                .call_hook("onGameStart", &[serde_json::Value::Null], &room);
        }
        for id in players
            .iter()
            .filter(|id| !self.plugin_prev_players.contains(id))
        {
            let player = panda_player(&room, *id);
            self.plugins.call_hook("onPlayerJoin", &[player], &room);
        }
        if !match_started && self.plugin_prev_match {
            self.plugins
                .call_hook("onGameStop", &[serde_json::Value::Null], &room);
        }

        for id in &controlling {
            if !self.plugin_prev_ball_control.contains(id) {
                self.plugins.call_hook(
                    "onPlayerBallControlStart",
                    &[panda_player(&room, *id)],
                    &room,
                );
            }
        }
        for id in &self.plugin_prev_ball_control {
            if !controlling.contains(id) {
                self.plugins.call_hook(
                    "onPlayerBallControlEnd",
                    &[panda_player(&room, *id)],
                    &room,
                );
            }
        }

        self.plugin_prev_players = players;
        self.plugin_prev_match = match_started;
        self.plugin_prev_ball_control = controlling;
    }

    fn room_event(&mut self, event: LiveEvent, actor: u32, delay: bool) {
        if self.replay.is_some() {
            return;
        }
        let actor = if self.online && self.host.is_none() {
            let Some(id) = self.local else {
                return;
            };
            id
        } else {
            actor
        };
        if !self
            .game
            .as_ref()
            .is_some_and(|g| crate::sim::allows_event(g, actor, &event))
        {
            return;
        }
        if self.online && self.host.is_none() {
            let frame = if delay { self.input_frame() } else { 0 };
            let action_id = self.live.next_action_id;
            let sent = self.live.commands.as_ref().is_some_and(|commands| {
                commands
                    .send(NetCommand::Action(frame, action_id, event.clone()))
                    .is_ok()
            });
            if sent {
                self.live.next_action_id = action_id.wrapping_add(1);
                if let Some(id) = self.local.and_then(|id| u16::try_from(id).ok()) {
                    self.live.clock.predict_local(FrameRecord {
                        frame,
                        delta: 0,
                        id,
                        tick: action_id,
                        event,
                    });
                }
            }
        } else if self.host.is_some() {
            self.host_schedule(event, actor, delay);
        } else {
            self.notify_live_event(actor, event.clone());
            if let Some(game) = &mut self.game {
                crate::sim::apply_event(game, actor, &event);
            }
            self.sync_room();
        }
    }

    fn sync_room(&mut self) {
        if let Some(game) = &self.game {
            self.match_started = game.is_running();
            self.room.locked = game.teams_locked;
            self.room.admin = self
                .local
                .and_then(|id| game.player(id))
                .is_some_and(|p| p.is_admin);
            self.room.score_limit = game.score_limit as usize;
            self.room.time_limit = game.time_limit_minutes as usize;
        }
    }

    fn kick_player(&mut self, id: u32, reason: Option<String>, banned: bool) {
        self.room_event(
            LiveEvent::PlayerLeave {
                id: id as i32,
                reason,
                banned,
            },
            0,
            false,
        );
    }

    fn drop_kicked_peer(&mut self, r: &FrameRecord) {
        let LiveEvent::PlayerLeave {
            id,
            reason: Some(reason),
            banned,
        } = &r.event
        else {
            return;
        };
        let by = Some(self.player_name(r.id.into()));
        let id = *id as u32;
        let Some(host) = &mut self.host else {
            return;
        };
        let Some(client) = host.clients.remove(&id) else {
            return;
        };
        host.session.players.remove(&id);
        if let Ok(data) = hb_proto::encode_host_message(&hb_proto::HostMessage::KickBan {
            banned: *banned,
            reason: reason.clone(),
            by,
        }) {
            let _ = host.link.commands.send(HostCommand::Send {
                client_id: client,
                channel: 0,
                data,
            });
        }
        let _ = host.link.commands.send(HostCommand::DropPeer {
            client_id: client,
            reason: if *banned { Some(4102) } else { None },
        });
    }

    fn plugin_set_disc_properties(
        &mut self,
        disc_id: i32,
        props: Option<&serde_json::Value>,
        player: bool,
    ) {
        let Some(props) = props.and_then(serde_json::Value::as_object) else {
            return;
        };
        let float = |keys: &[&str]| -> Option<f32> {
            keys.iter()
                .find_map(|key| props.get(*key))
                .and_then(panda_number)
                .map(|value| value as f32)
        };
        let integer = |keys: &[&str]| -> Option<i32> {
            keys.iter()
                .find_map(|key| props.get(*key))
                .and_then(panda_integer)
        };
        let floats = [
            float(&["x"]),
            float(&["y"]),
            float(&["xspeed"]),
            float(&["yspeed"]),
            float(&["xgravity"]),
            float(&["ygravity"]),
            float(&["radius"]),
            float(&["bCoeff", "b_coef"]),
            float(&["invMass", "inv_mass"]),
            float(&["damping"]),
        ];
        let ints = [
            integer(&["color"]),
            integer(&["cMask", "c_mask"]),
            integer(&["cGroup", "c_group"]),
        ];
        if floats.iter().all(Option::is_none) && ints.iter().all(Option::is_none) {
            return;
        }
        self.room_event(
            LiveEvent::DiscProperties {
                disc: disc_id,
                player,
                floats,
                ints,
            },
            0,
            false,
        );
    }

    fn plugin_set_stadium(&mut self, stadium: Stadium, name: String) {
        self.room_event(LiveEvent::StadiumChange { stadium }, 0, false);
        self.toast(format!("Stadium: {name}"));
    }

    fn apply_plugin_actions(&mut self) {
        let actions = self.plugins.take_actions();
        if actions.is_empty() || self.plugin_host_game().is_none() {
            return;
        }
        for action in actions {
            let Some(method) = action
                .get("method")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
            else {
                continue;
            };
            let args = action
                .get("args")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default();
            let first_id = || js::integer_id(args.first());
            let message = || js::string_or(args.first(), "");
            match method.as_str() {
                "sendChat" => {
                    self.room_event(LiveEvent::PlayerChat { message: message() }, 0, false)
                }
                "sendAnnouncement" => self.room_event(chat::announcement_action(&args), 0, false),
                "setPlayerAdmin" => {
                    let Some(id) = first_id() else { continue };
                    let admin = js::truthy(args.get(1));
                    self.room_event(LiveEvent::PlayerAdminChange { id, admin }, 0, false);
                }
                "setPlayerTeam" => {
                    let Some(id) = first_id() else { continue };

                    let team = panda_team_from_id(js::integer_id(args.get(1)).unwrap_or(0))
                        .unwrap_or(hb_core::Team::Spectator);
                    self.room_event(LiveEvent::PlayerTeamChange { id, team }, 0, false);
                }
                "kickPlayer" => {
                    let Some(id) = first_id() else { continue };
                    if id < 0 {
                        continue;
                    }
                    let reason = js::string_or(args.get(1), "");
                    let banned = js::truthy(args.get(2));
                    self.kick_player(id as u32, Some(reason), banned);
                }
                "clearBans" => {
                    if let Some(host) = &mut self.host {
                        let _ = host.link.commands.send(HostCommand::ClearBans);
                    }
                }
                "setCustomStadium" => {
                    let source = message();
                    match Stadium::from_json5(&source) {
                        Ok(stadium) => {
                            let name = if stadium.name.is_empty() {
                                "Custom".to_string()
                            } else {
                                stadium.name.clone()
                            };
                            self.plugin_set_stadium(stadium, name);
                        }
                        Err(error) => self.toast(format!("Invalid stadium: {}", error.0)),
                    }
                }
                "setDefaultStadium" => {
                    let name = message();
                    match Stadium::default_by_name(&name) {
                        Ok(stadium) => self.plugin_set_stadium(stadium, name),
                        Err(_) => {
                            let raw = js::string_lossless(args.first());
                            self.toast(format!("Default stadium \"{raw}\" does not exist."));
                        }
                    }
                }
                "setTeamsLock" => {
                    let locked = js::truthy(args.first());
                    self.room_event(LiveEvent::TeamsLock { locked }, 0, false);
                }
                "setTeamColors" => {
                    let team = match js::integer_id(args.first()) {
                        Some(1) => hb_core::Team::Red,
                        Some(2) => hb_core::Team::Blue,
                        _ => {
                            self.toast("El equipo debe ser 1 (rojo) o 2 (azul).");
                            continue;
                        }
                    };
                    let angle = args.get(1).and_then(js::number).unwrap_or(0.0);

                    let scaled = 256.0 * angle / 360.0;
                    let angle = if scaled.is_finite() {
                        js::round(scaled).rem_euclid(256.0) as u8
                    } else {
                        0
                    };
                    let text = if js::is_nullish(args.get(2)) {
                        0xffffff
                    } else {
                        args.get(2).map_or(0, js::int32)
                    };
                    self.room_event(
                        LiveEvent::TeamColors {
                            team,
                            colors: TeamColors {
                                angle,
                                text,
                                colors: panda_color_array(args.get(3)),
                            },
                        },
                        0,
                        false,
                    );
                }
                "startGame" => {
                    self.match_started = true;
                    self.room_event(LiveEvent::GameStart, 0, false);
                }
                "stopGame" => {
                    self.match_started = false;
                    self.room_event(LiveEvent::GameStop, 0, false);
                }
                "pauseGame" => {
                    let paused = js::truthy(args.first());
                    self.room_event(LiveEvent::Pause { paused }, 0, true);
                }
                "setPassword" => {
                    let password = if js::is_nullish(args.first()) {
                        None
                    } else {
                        args.first().map(js::string)
                    };
                    self.set_room_password(password);
                }
                "setPlayerAvatar" => {
                    let Some(id) = first_id() else { continue };
                    if id < 0 {
                        continue;
                    }
                    let avatar = if js::is_nullish(args.get(1)) {
                        None
                    } else {
                        args.get(1).map(js::string)
                    };
                    self.room_event(LiveEvent::PlayerAvatarUrl { avatar, id }, 0, false);
                }
                "setDiscProperties" => {
                    let index = first_id().unwrap_or(0);
                    self.plugin_set_disc_properties(index, args.get(1), false);
                }
                "setPlayerDiscProperties" => {
                    let index = first_id().unwrap_or(0);
                    self.plugin_set_disc_properties(index, args.get(1), true);
                }
                _ => {}
            }
        }
    }

    pub fn update(&mut self, dt: f64) {
        self.update_state(dt);
        self.sfx
            .set_volume(if self.sound_on { self.volume } else { 0. });
        let game = if !self.replay_export.busy && matches!(self.screen, Screen::Game | Screen::Room)
        {
            self.live.projected.as_ref().or(self.game.as_ref())
        } else {
            None
        };
        self.sfx.update(game, self.settings.sound_crowd, dt);
        text_edit::tick(dt as f32);
    }

    fn update_state(&mut self, dt: f64) {
        anim::set_reduced(!self.settings.ui_motion);
        glass::set_enabled(self.settings.glass);
        let elapsed = if dt.is_finite() { dt.max(0.) } else { 0. };
        let dt = elapsed.min(0.1);
        self.render_dt = if self.replay_export.busy { 0. } else { elapsed };
        self.clock += dt as f32;

        if self.screen == Screen::Rooms {
            let max = self.room_scroll_max();
            self.rooms.scroll_target = self.rooms.scroll_target.clamp(0.0, max);
            self.rooms.scroll = anim::scroll_position(
                self.rooms.scroll,
                self.rooms.scroll_target,
                dt as f32,
                anim::reduced(),
            );
        }
        self.chat.animate(dt as f32, anim::reduced());
        if self.dialog == Dialog::PickStadium {
            self.stadium_scroll = anim::scroll_position(
                self.stadium_scroll,
                self.stadium_target,
                dt as f32,
                anim::reduced(),
            );
        }
        if self.dialog == Dialog::ChangeLocation {
            self.location_scroll = anim::scroll_position(
                self.location_scroll,
                self.location_target,
                dt as f32,
                anim::reduced(),
            );
        }
        if self.settings.tab == settings_view::SETTINGS_TAB_THEMES
            && self.dialog == Dialog::Settings
        {
            theme_editor::tick(dt as f32, anim::reduced());
        }
        self.rank_scroll = anim::scroll_position(
            self.rank_scroll,
            self.rank_target,
            dt as f32,
            anim::reduced(),
        );
        self.music
            .animate_scroll(dt as f32, anim::reduced());
        if self.dialog == Dialog::Settings {
            self.settings_target = self.settings_target.min(self.settings_scroll_limit.get());
            self.settings_scroll = anim::scroll_position(
                self.settings_scroll,
                self.settings_target,
                dt as f32,
                anim::reduced(),
            );
        }
        if !self.loader_done {
            if let Some(at) = self.loader_fade {
                if at.elapsed() >= LOADER_FADE {
                    self.loader_fade = None;
                    self.loader_done = true;
                }
            } else if self.loader_start.elapsed() >= LOADER_AUTO {
                self.loader_fade = Some(Instant::now());
            }
        }
        if self.dialog != self.last_dialog {
            self.dialog_started = Instant::now();
            self.last_dialog = self.dialog;
        }
        if self.screen != self.last_screen {
            self.screen_started = Instant::now();
            if self.last_screen == Screen::Room {
                self.roster_drag = None;
            }
            self.last_screen = self.screen;
        }

        let typing = self.focus == Focus::Chat;
        if !typing {
            self.chat_editor.dismiss();
        }
        if self.online
            && self.replay.is_none()
            && self.live.sent_typing != typing
            && !self
                .live
                .typing_at
                .is_some_and(|t| t.elapsed() < Duration::from_secs(1))
        {
            if let Some(id) = self.local {
                self.live.sent_typing = typing;
                self.live.typing_at = Some(Instant::now());
                self.room_event(
                    LiveEvent::Avatar {
                        value: if typing { 0 } else { 1 },
                    },
                    id,
                    false,
                );
            }
        }
        self.sample_ball_motion();
        self.poll_ball_color();
        self.poll_rooms();
        self.poll_join();
        self.poll_host();
        if self.defer_background() {
            self.background_deferred = self.background_deferred.saturating_add(1);
        } else {
            self.background_deferred = 0;
            self.poll_background();
        }

        self.music.poll(elapsed);

        if !matches!(self.screen, Screen::Game | Screen::Room) {
            self.fps = 0.;
            self.frame_count = 0;
            self.fps_clock = 0.;
        } else {
            self.fps_clock += elapsed as f32;
        }

        if let Some((_, ttl)) = &mut self.toast {
            *ttl -= dt as f32;
            if *ttl <= 0.0 {
                self.toast = None;
            }
        }

        if self.updater.poll() {
            self.quit_requested = true;
        }

        self.set_game_input(self.input, elapsed);
        if self.host.is_some() {
            if matches!(self.screen, Screen::Game | Screen::Room) {
                let outputs = if let (Some(host), Some(game)) = (&mut self.host, &mut self.game) {
                    let out = host.session.advance(game, elapsed);
                    self.match_started = host.session.match_started;
                    out
                } else {
                    Vec::new()
                };
                self.send_host_outputs(outputs);

                self.flush_host_activity();
                if let (Some(host), Some(game)) =
                    (&self.host, self.game.as_ref().filter(|g| g.is_running()))
                {
                    let scratch = game.copy_for_view(&mut self.live.projected);
                    host.session
                        .project(scratch, self.live.handicap, self.live.extrapolation);
                } else {
                    self.live.projected = None;
                }
                self.sync_room();
                if !self.match_started {
                    self.screen = Screen::Room;
                }
            }
            return;
        }

        if !matches!(self.screen, Screen::Game | Screen::Room)
            || (self.is_practice() && self.dialog != Dialog::None)
        {
            self.last_frame = Instant::now();
            self.accumulator = 0.0;
            self.live.projected = None;
            return;
        }

        if self.online {
            if !matches!(self.live.status, JoinStatus::Connected) {
                return;
            }
            self.advance_online();
            if self.online {
                let ahead = self.estimated_frame() - f64::from(self.live.clock.frame)
                    + f64::from(self.live.handicap)
                    + self.live.extrapolation;
                if let Some(game) = self.game.as_ref().filter(|g| g.is_running() && ahead > 0.) {
                    self.live
                        .clock
                        .sample(game, &mut self.live.projected, ahead);
                } else {
                    self.live.projected = None;
                }
            } else {
                self.live.projected = None;
            }

            return;
        }

        if self.replay.is_some() {

            if self.replay_export.busy {
                return;
            }
            let was_running = self.match_started;
            self.advance_replay(elapsed);
            self.sync_room();
            if !self.match_started {
                self.screen = Screen::Room;
            } else if !was_running {
                self.screen = Screen::Game;
            }
            return;
        }

        self.accumulator += elapsed;
        let mut steps = 0;
        while self.accumulator >= hb_core::physics::DT && steps < 8 {
            let Some(game) = self.game.as_mut() else {
                break;
            };
            game.tick();
            self.match_started = game.is_running();
            self.record_goals(0);
            self.accumulator -= hb_core::physics::DT;
            steps += 1;
        }

        if let Some(game) = self
            .game
            .as_ref()
            .filter(|g| g.is_running() && g.pause_ticks() == 0)
        {
            let fraction = (self.accumulator / hb_core::physics::DT).clamp(0., 1.);
            if fraction > 0. || self.live.projected.is_some() {
                let view = game.copy_for_view(&mut self.live.projected);
                if fraction > 0. {
                    view.step(fraction);
                }
            }
        } else {
            self.live.projected = None;
        }
    }

    /// Non-urgent polling (profiles, plugins, presence...) may wait a couple of frames
    /// while a match frame is carrying a key press.
    fn defer_background(&self) -> bool {
        self.background_deferred < 2
            && crate::latency::input_frame()
            && matches!(self.screen, Screen::Game | Screen::Room)
            && self.game.as_ref().is_some_and(|g| g.is_running())
    }

    fn poll_background(&mut self) {
        self.poll_captcha();
        if self.profiles.poll_room_tags() {
            self.room_panel.get_mut().invalidate();
        }
        if let Some(player) = self.profiles.poll_player() {
            if self.profile_detail.as_ref().is_some_and(|current| {
                !current.uid.is_empty() && current.uid == player.uid
                    || current.uid.is_empty()
                        && player.uid.is_empty()
                        && current.name == player.name
            }) {
                self.profile_detail = Some(player);
            }
        }
        if let Some(mut snapshot) = self.profiles.poll() {
            if let Some(stats) = snapshot
                .own
                .as_ref()
                .and_then(|profile| profile.stats.as_ref())
            {
                self.stats = stats.clone();
                    }
            if !self.nickname.is_empty() {
                let uid = profile_uid();
                if crate::content::local_storage::get("pandaProfileDeleted").as_deref()
                    != Some(&uid)
                    && !snapshot.ranking.iter().any(|p| p.uid == uid)
                {
                    snapshot
                        .ranking
                        .push(crate::content::profiles::PandaProfile {
                            uid,
                            name: self.nickname.clone(),
                            stats: Some(self.stats.clone()),
                            ..Default::default()
                        });
                    snapshot.ranking.sort_by_key(|p| {
                        std::cmp::Reverse(crate::content::profiles_client::rank_key(
                            p.stats.as_ref(),
                        ))
                    });
                }
            }
            self.profile_snapshot = snapshot;
        }
        self.profiles.ensure_notice_listener();
        if let Some(text) = self.profiles.poll_notice() {
            let already_showing = self.dialog == Dialog::Simple
                && matches!(self.simple.primary, Some(Action::RestartApp));
            if !already_showing {
                let uid = profile_uid();
                let _ = crate::content::profiles_client::clear_own_data(&uid);
                self.stats = Default::default();
                self.observations = Default::default();
                        self.profile_color = settings_view::load_color(AccentTarget::Card);
                self.name_tag = settings_view::load_color(AccentTarget::Name);
                self.profile_snapshot.own = None;
                self.profile_snapshot.ranking.clear();
                self.profile_panel = ProfilePanel::Closed;
                self.dialog = Dialog::Simple;
                self.simple = SimpleDialogState {
                    title: "Estadísticas restablecidas".into(),
                    content: text,
                    buttons: vec!["Ok".into()],
                    affirmative: None,
                    primary: Some(Action::RestartApp),
                };
            }
        }
        self.plugins.tick();
        if self.replay.is_none() {
            self.poll_plugin_events();
        }
        self.apply_plugin_actions();
        if let Some(result) = self.profiles.poll_delete() {
            if result.ok && crate::content::profiles_client::clear_own_data(&result.uid) {
                self.stats = Default::default();
                self.observations = Default::default();
                        self.profile_color = settings_view::load_color(AccentTarget::Card);
                self.name_tag = settings_view::load_color(AccentTarget::Name);
                self.profile_snapshot.own = None;
                self.profile_snapshot
                    .ranking
                    .retain(|p| p.uid != result.uid);
                self.profile_panel = ProfilePanel::Closed;
                self.dialog = Dialog::Simple;
                self.simple = SimpleDialogState {
                    title: "Perfil borrado".into(),
                    content: "Las stats fueron borradas.".into(),
                    buttons: vec!["Ok".into()],
                    affirmative: None,
                    primary: Some(Action::RestartApp),
                };
            } else {
                self.toast(format!(
                    "No se pudo eliminar: {}",
                    result.error.unwrap_or_else(|| "error".into())
                ));
            }
        }
        if let Some(rpc) = &self.rpc {
            rpc.set_room(
                self.online && matches!(self.screen, Screen::Room | Screen::Game),
                &self.room.name,
                &self.room.link,
            );
        }
    }

    fn note_render_frame(&mut self) {
        self.frame_count += 1;
        if self.fps_clock >= 0.5 {
            self.fps = self.frame_count as f32 / self.fps_clock;
            self.frame_count = 0;
            self.fps_clock = 0.0;
        }
    }

    fn take_frame_hits(&mut self) -> Vec<Hit> {
        let mut hits = std::mem::take(&mut self.hits);

        hits.clear();
        hits
    }

    pub fn draw(&mut self, ui: &Ui) {
        glass::begin_frame();
        crate::latency::set_in_match(
            matches!(self.screen, Screen::Game | Screen::Room)
                && self.replay.is_none()
                && self.game.as_ref().is_some_and(|g| g.is_running()),
        );
        if ui.select_font(self.settings.font) {
            self.chat.invalidate_layout();
        }
        text_edit::sync(self.focus, self.focused_text(), ui);
        let mut hits = self.take_frame_hits();
        let mut editor_slider = None;
        let screen_alpha = self.screen_alpha();
        {
            let mut canvas = screens::Canvas {
                ui,
                hits: &mut hits,
                mouse: self.mouse,
                now: self.clock,
            };
            if suspend_match_scene(self.screen, self.dialog) {

                canvas.ui.background();
                if self.screen == Screen::Room && self.dialog == Dialog::None {
                    screens::room_view(self, &mut canvas);
                    if self.replay.is_some() {
                        screens::replay_overlay(self, &mut canvas);
                    }
                    screens::room_overlay(self, &mut canvas);
                }
            } else {
                match self.screen {
                    Screen::Loader => screens::loader(&mut canvas, 1.0),
                    Screen::Unsupported => screens::unsupported(&mut canvas),
                    Screen::Home => lobby::draw(self, &mut canvas),
                    Screen::Rooms => room_browser::draw(self, &mut canvas),
                    Screen::RoomPassword => screens::room_password(self, &mut canvas),
                    Screen::CreateRoom => screens::create_room(self, &mut canvas),
                    Screen::Connecting => screens::connecting(self, &mut canvas),
                    Screen::Disconnected => screens::disconnected(self, &mut canvas),
                    Screen::Room => {
                        screens::game(self, &mut canvas);
                        screens::room_view(self, &mut canvas);
                        if self.replay.is_some() {
                            screens::replay_overlay(self, &mut canvas);
                        }
                    }
                    Screen::Game => screens::game(self, &mut canvas),
                }
            }

            let fade = if matches!(self.screen, Screen::Room | Screen::Game) {
                0.
            } else {
                1.0 - screen_alpha
            };
            if fade > 0.001 {
                let body = theme::get().BODY_B;
                canvas.ui.fill_rect(
                    0.0,
                    0.0,
                    canvas.width(),
                    canvas.height(),
                    Color::new(body.r, body.g, body.b, 0.75 * fade),
                );
            }
            let dialog_open = self.dialog != Dialog::None;
            if dialog_open {
                screens::dialog(self, &mut canvas);
            } else {

                if self.replay_export.visible {
                    let (duration, goals) = self.replay.as_ref().map_or((0., 0), |p| {
                        (
                            f64::from(p.replay.total_frames) / 60.,
                            p.replay.goal_markers.len(),
                        )
                    });
                    replay_export::draw(&mut canvas, &self.replay_export, duration, goals);
                }

                if self.plugins.visible {
                    plugins_view::draw(&mut canvas, &mut self.plugins, self.focus);
                }
            }

            let docked_launcher = screens::music_in_header(self, &canvas);
            if self.replay.is_none() {
                if self.music.visible && (self.music.open || self.music.mini) {
                    let frame = self.music_frame(canvas.width(), canvas.height());
                    self.music.layout_lyrics(ui, self.settings.font);
                    glass::suppress(true);
                    music_view::draw(&mut canvas, &self.music.view_state(false), frame);
                    glass::suppress(false);
                } else if !docked_launcher {
                    glass::suppress(true);
                    music_view::draw_fab(&mut canvas, &theme::get());
                    glass::suppress(false);
                }
            }

            if matches!(
                self.screen,
                Screen::Home
                    | Screen::Rooms
                    | Screen::RoomPassword
                    | Screen::CreateRoom
                    | Screen::Connecting
                    | Screen::Disconnected
                    | Screen::Unsupported
            ) {
                screens::header(self, &mut canvas);
            }

            if let Some((message, ttl)) = &self.toast {
                let alpha = (ttl * 3.0).clamp(0.0, 1.0);
                let size = 15.0;
                let width = ui.width(message, size, true) + 28.0;
                let x = canvas.width() / 2.0 - width / 2.0;
                let y = canvas.height() - 56.0 + anim::enter("toast", 12.0);
                let shadow = Color::new(0.0, 0.0, 0.0, 0.35 * alpha);
                ui.soft_shadow(x, y, width, 34.0, 17.0, 18.0, 6.0, shadow);
                ui.fill_round(
                    x,
                    y,
                    width,
                    34.0,
                    17.0,
                    Color::new(0.07, 0.09, 0.11, 0.94 * alpha),
                );
                let edge = Color::new(1.0, 1.0, 1.0, 0.10 * alpha);
                ui.stroke_round(x, y, width, 34.0, 17.0, 1.0, edge);
                ui.text_centered(
                    message,
                    x + width / 2.0,
                    paint::baseline(y, 34.0, size),
                    size,
                    Color::new(1.0, 1.0, 1.0, alpha),
                    true,
                );
            }
            if let Some(select) = &self.select {
                settings_view::draw_select_popup(&mut canvas, select);
            }

            if self.dialog == Dialog::Settings
                && self.settings.tab == settings_view::SETTINGS_TAB_PROFILE
                && self.profile_panel != ProfilePanel::Closed
            {
                settings_view::profile_overlay(self, &mut canvas);
            }

            if let Some(editor) = &mut self.image_editor {
                let editor_layout = image_editor_view::draw(&mut canvas, editor);
                editor_slider = Some(editor_layout.slider);
            }

            let loader_alpha = if self.loader_done || anim::reduced() {
                None
            } else if self.loader_start.elapsed() >= LOADER_AUTO {
                self.loader_fade.map(|at| {
                    1.0 - (at.elapsed().as_secs_f32() / LOADER_FADE.as_secs_f32()).clamp(0.0, 1.0)
                })
            } else {
                Some(1.0)
            };
            if let Some(alpha) = loader_alpha {
                screens::loader(&mut canvas, alpha);
            }

            if self.updater.visible {
                updater_view::draw(&self.updater, &mut canvas);
            }
        }
        ui.wallpapers.borrow_mut().finish_frame();
        if matches!(self.screen, Screen::Game | Screen::Room) && self.dialog != Dialog::Settings {
            self.note_render_frame();
        }
        self.hits = hits;
        self.image_editor_slider = editor_slider;
        if self.dialog == Dialog::Settings {
            self.settings_scroll = self.settings_scroll.min(self.settings_scroll_limit.get());
        }
    }

    pub(crate) fn set_external_hits(&mut self, hits: Vec<Hit>) {
        self.hits = hits;
    }

    pub(crate) fn set_external_image_editor_scale(&mut self, scale: f64) {
        self.image_editor_drag_radius = (96.0 * scale).max(1.0);
    }

    pub(crate) fn set_external_settings_scroll_limit(&mut self, limit: f32) {
        let limit = if limit.is_finite() { limit.max(0.0) } else { 0.0 };
        self.settings_scroll_limit.set(limit);
        self.settings_target = self.settings_target.min(limit);
        self.settings_scroll = self.settings_scroll.min(limit);
    }

    pub fn click(&mut self, shift: bool) -> bool {
        self.click_button(HitButton::Left, shift)
    }

    pub fn double_click(&mut self) -> bool {
        if self.dialog == Dialog::None {
            match self.pointed_left() {
                Some(Action::ChatCaret(_) | Action::Focus(Focus::Chat)) => {
                    self.focus = Focus::Chat;
                    self.chat_editor.select_all();
                    return true;
                }
                Some(Action::ChatLog) => return self.chat.select_paragraph(),
                Some(Action::SelectRoom(i)) if self.screen == Screen::Rooms => {
                    self.apply(Action::SelectRoom(*i));
                    self.apply(Action::JoinSelectedRoom);
                    return true;
                }
                _ => {}
            }
        }
        self.text_double_click()
    }

    pub fn right_click(&mut self) -> bool {
        self.click_button(HitButton::Right, false)
    }

    fn pointed_left(&self) -> Option<&Action> {
        let p = macroquad::prelude::vec2(self.mouse.0, self.mouse.1);
        self.hits
            .iter()
            .rev()
            .find(|h| (h.blocker || h.button == HitButton::Left) && h.rect.contains(p))
            .filter(|h| !h.blocker)
            .map(|h| &h.action)
    }

    fn click_button(&mut self, button: HitButton, shift: bool) -> bool {
        let point = self.mouse;

        let mut found = None;
        for hit in self.hits.iter().rev() {
            if point.0 < hit.rect.x
                || point.0 > hit.rect.x + hit.rect.w
                || point.1 < hit.rect.y
                || point.1 > hit.rect.y + hit.rect.h
            {
                continue;
            }
            if hit.blocker {
                return false;
            }
            if hit.button == button {
                found = Some(hit);
                break;
            }
        }
        let rect = found.map(|hit| hit.rect);
        let action = found.map(|hit| hit.action.clone());
        if !matches!(action, Some(Action::ChatLog | Action::ChatScrollBar(_))) {
            self.chat.deselect();
        }
        text_edit::release();
        self.commit_export_time();
        let action = match action {
            Some(Action::RoomLimitMenu { time }) => Some(Action::OpenSelect {
                options: room_panel::LIMITS.iter().map(|s| s.to_string()).collect(),
                actions: (0..room_panel::LIMITS.len())
                    .map(if time {
                        Action::RoomSetTimeLimit
                    } else {
                        Action::RoomSetScoreLimit
                    })
                    .collect(),
                selected: if time {
                    self.room.time_limit
                } else {
                    self.room.score_limit
                }
                .min(14),
            }),
            other => other,
        };
        if let Some(Action::OpenSelect {
            options,
            actions,
            selected,
        }) = action
        {
            self.select = Some(SelectState {
                options,
                actions,
                selected,
                scroll: 0,
                rect: rect.unwrap(),
            });
            return true;
        }
        match action {
            Some(Action::Focus(focus)) if button == HitButton::Left => {
                if let Some(field) = text_edit::Field::from_focus(focus) {
                    self.focus = focus;
                    self.sync_text_edit();
                    if rect.is_some() {
                        text_edit::press(field, point.0, shift);
                    }
                    return true;
                }
                self.focus = focus;
                true
            }
            Some(Action::ColorAngle(target)) => {
                self.profile_angle_drag = rect.map(|r| (target, r));
                self.mouse_held(true);
                true
            }
            Some(Action::ScrollThumb(model)) => {
                self.scroll_capture = rect.map(|r| scrollbar::Capture::new(model, r, self.mouse));
                self.mouse_held(true);
                true
            }
            Some(Action::MusicRange { volume }) => {
                self.music_range = rect.map(|r| (r, volume));
                self.mouse_held(true);
                true
            }
            Some(action) => {
                if !matches!(
                    action,
                    Action::Focus(_)
                        | Action::Plugins(_)
                        | Action::ChatResize
                        | Action::CompleteChat(_)
                        | Action::ChatCaret(_)
                ) {
                    self.focus = Focus::None;
                }
                self.apply(action);
                true
            }
            None => {
                self.focus = Focus::None;
                false
            }
        }
    }

    pub(crate) fn set_external_music_scale(&mut self, scale: f32) {
        self.music_external_scale = if scale.is_finite() { scale.max(0.5) } else { 1.0 };
    }

    pub(crate) fn music_frame(&self, w: f32, h: f32) -> music_window::Frame {
        let dpr = self.music_external_scale.max(0.5);
        let mut frame = music_window::Frame::fit(
            (w / dpr, h / dpr),
            screens::header_visible(self),
            self.music.mini,
            self.music.vm.scale(),
            self.music.widget_pos.map(|p| (p.left as f32, p.top as f32)),
        );
        frame.x *= dpr;
        frame.y *= dpr;
        frame.w *= dpr;
        frame.h *= dpr;
        frame.zoom *= dpr;
        frame
    }

    pub fn mouse_held(&mut self, down: bool) {
        if text_edit::dragging() {
            text_edit::drag(self.mouse.0, down);
            return;
        }
        if self.plugins.dragging_code() {
            let target = (down && self.plugins.editing() && self.focus == Focus::PluginScriptCode)
                .then(|| {
                    self.hits
                        .iter()
                        .find(|h| {
                            matches!(h.action, Action::Plugins(PluginAction::ClickCode { .. }))
                        })
                        .map(|h| plugins_view::code_target(&self.plugins, h.rect, self.mouse))
                })
                .flatten();
            self.plugins.drag_code(target);
        }
        if let Some((id, origin)) = self.roster_drag {
            if !down {
                self.roster_drag = None;
                if self.screen != Screen::Room
                    || self.dialog != Dialog::None
                    || self.plugins.visible
                    || self.select.is_some()
                {
                    return;
                }
                if (self.mouse.0 - origin.0).hypot(self.mouse.1 - origin.1) < 4. {
                    if matches!(self.pointed_left(),Some(Action::RoomRow(row)) if *row==id) {
                        self.apply(Action::RoomPlayerMenu(id));
                    }
                } else if self.room.admin && self.replay.is_none() {
                    let point = macroquad::prelude::vec2(self.mouse.0, self.mouse.1);
                    if let Some(Action::RoomDrop(team)) = self
                        .hits
                        .iter()
                        .rev()
                        .find(|h| {
                            (h.blocker || h.button == HitButton::DragTarget)
                                && h.rect.contains(point)
                        })
                        .map(|h| &h.action)
                    {
                        self.room_event(
                            LiveEvent::PlayerTeamChange {
                                id: id as i32,
                                team: *team,
                            },
                            0,
                            false,
                        );
                    }
                }
            }
            return;
        }
        if let Some((target, r)) = self.profile_angle_drag {
            target.color_mut(self).d =
                (((self.mouse.0 - r.x) / r.w.max(1.)).clamp(0., 1.) * 72.).round() as f64 * 5.;
            if !down {
                self.profile_angle_drag = None;
                self.commit_color(target);
            }
            return;
        }
        if let Some(d) = self.scroll_capture {
            let (surface, value) = d.sample(self.mouse);
            match surface {
                scrollbar::Surface::Settings => {
                    self.settings_scroll = value;
                    self.settings_target = value;
                }
                scrollbar::Surface::Team(i) => {
                    self.room_panel.get_mut().first[i] =
                        (value / room_panel::row_step(self.settings.density)).round() as usize
                }
                scrollbar::Surface::Ranking => {
                    self.rank_scroll = value;
                    self.rank_target = value;
                }
                scrollbar::Surface::Preview => theme_editor::scroll_to(value),
                scrollbar::Surface::Music => self.music.scroll_to(value),
                scrollbar::Surface::Similar => self.music.scroll_similar_to(value),
                scrollbar::Surface::Shelf(i) => self.music.scroll_shelf_to(i, value),
            }
            if !down {
                self.scroll_capture = None;
            }
            return;
        }
        if let Some((r, volume)) = self.music_range {
            if !self.music.visible || self.replay.is_some() || self.updater.visible {
                self.music_range = None;
                self.music.scrub = None;
                return;
            }
            let value = ((self.mouse.0 - r.x) / r.w.max(1.)).clamp(0., 1.);
            if volume {
                self.music.drag_volume(value, !down);
            } else if down {
                self.music.scrub = Some(f64::from(value) * self.music.vm.duration());
            } else {
                self.music.scrub = None;
                self.music
                    .apply(MusicUiAction::Seek(value * self.music.vm.duration() as f32));
            }
            if !down {
                self.music_range = None;
            }
            return;
        }
        if let Some(mut drag) = self.music_gesture.take() {
            if self.music.visible && self.replay.is_none() && !self.updater.visible {
                if let Some((frame, scale)) = drag.update(
                    self.mouse,
                    (layout_width(), layout_height()),
                    screens::header_visible(self),
                    self.music.mini,
                    self.music.vm.scale(),
                ) {
                    let dpr = self.music_external_scale.max(0.5);
                    self.music
                        .place_window(frame.x / dpr, frame.y / dpr, drag.resize.then_some(scale));
                }
                if down {
                    self.music_gesture = Some(drag);
                } else if drag.moved {
                    self.music.save_window(drag.resize);
                }
            }
            return;
        }
        if self.chat.drag(self.mouse.1, down) {
            return;
        }
        if let Some((start_y, start_height)) = self.chat_drag {
            self.settings.chat_height = (start_height + start_y - self.mouse.1)
                .round()
                .clamp(66., 400.) as usize;
            self.chat_hidden = false;
            self.focus = Focus::None;
            if !down {
                self.chat_drag = None;
                self.save_settings();
            }
            return;
        }
        if !down {
            if self.volume_drag {
                self.save_settings();
            }
            self.volume_drag = false;
            self.room_scroll_drag = false;
            theme_editor::end_drag();
            if let Some(editor) = &mut self.image_editor {
                editor.drag = None;
            }
            if self.music.queue_drag_from.is_some() {
                let point = self.mouse;
                let drop = self.hits.iter().rev().find(|hit| {
                    hit.button == HitButton::DragTarget
                        && point.0 >= hit.rect.x
                        && point.0 <= hit.rect.x + hit.rect.w
                        && point.1 >= hit.rect.y
                        && point.1 <= hit.rect.y + hit.rect.h
                });
                let action = drop.and_then(|hit| match &hit.action {
                    Action::Music(action) => Some(action.clone()),
                    _ => None,
                });
                if let Some(action) = action {
                    if let Some(notice) = self.music.apply(action) {
                        self.toast(notice);
                    }
                } else {
                    self.music.queue_drag_from = None;
                }
            }
            return;
        }
        if self.room_scroll_drag {
            if let Some(hit) = self.hits.iter().rev().find(|hit| {
                matches!(hit.action, Action::RoomScrollTo(_))
                    && self.mouse.0 >= hit.rect.x
                    && self.mouse.0 <= hit.rect.x + hit.rect.w
            }) {
                let fraction = ((self.mouse.1 - hit.rect.y) / hit.rect.h.max(1.0)).clamp(0.0, 1.0);
                self.rooms.scroll_target = fraction * self.room_scroll_max();
            }
            return;
        }
        if theme_editor::is_dragging() {
            theme_editor::drag(self.mouse);
            return;
        }
        if let Some(editor) = &mut self.image_editor {
            match editor.drag {
                Some(ImageEditorDrag::Zoom) => {
                    if let Some(slider) = self.image_editor_slider {
                        editor.fit.zoom = image_editor_view::zoom_from_mouse(self.mouse, slider);
                    }
                }
                Some(ImageEditorDrag::Pan { last }) => {
                    editor.fit = editor.fit.from_drag(
                        (self.mouse.0 - last.0) as f64,
                        (self.mouse.1 - last.1) as f64,
                        self.image_editor_drag_radius,
                    );
                    editor.drag = Some(ImageEditorDrag::Pan { last: self.mouse });
                }
                None => {}
            }
            return;
        }
        if self.volume_drag {
            if let Some(bar) = self.volume_bar {
                if bar.h > 0.0 {
                    let fraction = 1.0 - (self.mouse.1 - bar.y) / bar.h;
                    self.volume = fraction.clamp(0.0, 1.0);
                    self.sound_on = true;
                }
            }
        }
    }

    fn reset_settings_scroll(&mut self) {
        self.settings_scroll = 0.;
        self.settings_target = 0.;
    }
    pub fn horizontal_wheel(&mut self, delta: f32) -> bool {
        self.music.visible
            && self.replay.is_none()
            && self
                .music_frame(layout_width(), layout_height())
                .contains(self.mouse)
            && self.music.scroll_shelf(delta)
    }
    pub fn wheel(&mut self, delta: f32) {
        if self.profile_panel != ProfilePanel::Closed {
            if self.profile_panel == ProfilePanel::More {
                self.rank_target = (self.rank_target - anim::wheel_pixels(delta, 48.))
                    .clamp(0., self.rank_limit.get());
            }
            return;
        }
        if self.image_editor.is_some() {
            return;
        }

        if self.music.visible && (self.music.open || self.music.mini) && self.replay.is_none() {
            let frame = self.music_frame(layout_width(), layout_height());
            if frame.contains(self.mouse) {
                self.music.scroll_by(delta, frame.local(self.mouse));
                return;
            }
        }
        if let Some(select) = &mut self.select {
            let visible = settings_view::select_visible_rows(layout_height());
            let max = select.options.len().saturating_sub(visible);
            let step = if delta > 0.0 { -1_i32 } else { 1 };
            select.scroll = (select.scroll as i32 + step).clamp(0, max as i32) as usize;
            return;
        }
        let pointer = macroquad::prelude::vec2(self.mouse.0, self.mouse.1);
        if let Some(Action::WheelRows(area, max)) = self
            .hits
            .iter()
            .rev()
            .find(|h| (h.blocker || h.button == HitButton::Wheel) && h.rect.contains(pointer))
            .map(|h| &h.action)
        {
            let row = room_panel::row_step(self.settings.density);
            let step = (-anim::wheel_pixels(delta, row) / row).round() as isize;
            let step = if step == 0 {
                -delta.signum() as isize
            } else {
                step
            };
            match *area {
                WheelArea::Team(i) => {
                    let first = &mut self.room_panel.get_mut().first[i];
                    *first = (*first).min(*max).saturating_add_signed(step).min(*max);
                }
                WheelArea::Plugins(pane) => self.plugins.scroll(pane, step, *max),
            }
            return;
        }
        if self.plugins.visible {
            return;
        }
        match self.dialog {
            Dialog::PickStadium => {
                let rows = self.stadiums.len() as f32;
                let max = (rows * 22.0 - 340.0).max(0.0);
                self.stadium_target =
                    (self.stadium_target - anim::wheel_pixels(delta, 48.)).clamp(0.0, max);
                return;
            }
            Dialog::ChangeLocation => {
                let rows = countries::COUNTRIES.len() as f32;
                let max = (rows * 22.0 - 400.0).max(0.0);
                self.location_target =
                    (self.location_target - anim::wheel_pixels(delta, 48.)).clamp(0.0, max);
                return;
            }
            Dialog::Settings => {
                if self.settings.tab == settings_view::SETTINGS_TAB_THEMES
                    && self.settings.theme_sub == 1
                    && theme_editor::wheel(self.mouse, delta)
                {
                    return;
                }
                let step = if delta.abs() > 8.0 {
                    delta
                } else {
                    delta * 48.0
                };
                self.settings_target =
                    (self.settings_target - step).clamp(0.0, self.settings_scroll_limit.get());
                return;
            }
            _ => {}
        }
        match self.pointed_left() {
            Some(Action::CompleteChat(_)) if self.focus == Focus::Chat => {
                self.chat_editor.wheel(if delta > 0. { -1 } else { 1 });
                return;
            }
            Some(Action::ChatLog | Action::ChatScrollBar(_)) => {
                self.chat.scroll(anim::wheel_pixels(delta, 48.));
                return;
            }
            _ => {}
        }
        if self.screen == Screen::Rooms && self.dialog == Dialog::None {
            let (row_h, _, max) = self.room_scroll_metrics();

            let pixels = if delta.abs() > 8.0 {
                delta
            } else {
                delta * row_h * 1.5
            };
            let step = pixels.clamp(-2.0 * row_h, 2.0 * row_h);
            self.rooms.scroll_target = (self.rooms.scroll_target - step).clamp(0.0, max);
        }
    }

    fn room_scroll_metrics(&self) -> (f32, f32, f32) {
        let rows = self.visible_rooms().len() as f32;
        let row_h = layout::row_height(self.settings.density);

        let viewport = self.rooms.viewport.get().unwrap_or(360.0);
        let max = (rows * row_h - viewport).max(0.0);
        (row_h, viewport, max)
    }

    pub fn room_scroll_max(&self) -> f32 {
        self.room_scroll_metrics().2
    }

    pub fn page_rooms(&mut self, pages: f32) {
        if self.screen != Screen::Rooms || self.dialog != Dialog::None {
            return;
        }
        let (_, viewport, max) = self.room_scroll_metrics();
        self.rooms.scroll_target = (self.rooms.scroll_target + pages * viewport).clamp(0.0, max);
    }

    pub fn ping_stats(&self) -> (Option<u32>, Option<u32>) {
        let Some(host) = &self.host else {
            return if self.online {
                (Some(self.live.rtt_ms), Some(self.live.rtt_ms))
            } else {
                (None, None)
            };
        };
        let mut pings = host.session.players.values().map(|p| p.ping);
        let Some(first) = pings.next() else {
            return (None, None);
        };
        let (min, max) = pings.fold((first, first), |(lo, hi), n| (lo.min(n), hi.max(n)));
        (Some(min), Some(max))
    }

    pub fn plugin_editor_key(&mut self, key: &str, ctrl: bool) -> bool {
        if !self.plugins.visible || !self.plugins.editing() || self.focus != Focus::PluginScriptCode
        {
            return false;
        }
        self.plugins.editor_key(key, ctrl)
    }

    fn plugin_field(&mut self) -> Option<(&mut String, usize)> {
        if !self.plugins.visible || !self.plugins.can_manage() {
            return None;
        }
        match self.focus {
            Focus::PluginScriptName => Some((&mut self.plugins.editor_name, 80)),
            Focus::PluginValue => self.plugins.value_draft.as_mut().map(|(_, s)| (s, 16000)),
            _ => None,
        }
    }

    pub fn plugin_paste(&mut self, text: &str) {
        if !self.plugins.visible || !self.plugins.can_manage() {
            return;
        }
        if self.focus == Focus::PluginScriptCode && self.plugins.editing() {
            self.plugins.paste_code(text);
        } else if self.plugin_field().is_some() {
            for ch in text.chars().filter(|ch| !ch.is_control()) {
                self.plugin_field_char(ch);
            }
        }
    }

    fn plugin_field_char(&mut self, ch: char) {
        let selected = std::mem::take(&mut self.plugins.select_field);
        if let Some((field, max)) = self.plugin_field() {
            if selected {
                field.clear();
            }
            if field.chars().count() < max {
                field.push(ch);
            }
        }
    }
    pub(crate) fn match_chat_shortcut(&mut self, key: &str) -> bool {
        if !matches!(self.screen, Screen::Game | Screen::Room)
            || self.dialog != Dialog::None
            || self.select.is_some()
            || self.plugins.visible
            || self.image_editor.is_some()
            || self.replay_export.visible
            || self.updater.visible
        {
            return false;
        }
        if key == "copy" && self.focus == Focus::None {
            if let Some(text) = self.chat.selected_text() {
                crate::platform::clipboard_set(&text);
                return true;
            }
        }
        if key == "all"
            && self.focus == Focus::None
            && (self.chat.has_selection() || matches!(self.pointed_left(), Some(Action::ChatLog)))
        {
            return self.chat.select_all();
        }

        if key == "paste"
            && self.focus == Focus::None
            && self.chat.has_selection()
            && self.replay.is_none()
        {
            self.chat.deselect();
            self.focus = Focus::Chat;
        }
        if self.focus != Focus::Chat {
            return false;
        }
        match key {
            "all" => self.chat_editor.select_all(),
            "copy" => {
                if let Some(r) = self.chat_editor.selection() {
                    crate::platform::clipboard_set(&self.chat_input()[r]);
                }
            }
            "cut" => {
                if let Some(r) = self.chat_editor.selection() {
                    crate::platform::clipboard_set(&self.chat_input()[r]);
                    self.chat_editor.erase(false);
                    self.refresh_chat_menu();
                }
            }
            "paste" => {
                if let Some(text) = crate::platform::clipboard_get() {
                    for ch in text
                        .lines()
                        .flat_map(|l| std::iter::once(' ').chain(l.chars()))
                        .skip(1)
                        .map(|c| if c == '\t' { ' ' } else { c })
                        .filter(|c| !c.is_control())
                    {
                        if !self.chat_editor.insert(ch) {
                            break;
                        }
                    }
                    self.refresh_chat_menu();
                }
            }
            _ => return false,
        }
        true
    }
    pub fn plugin_shortcut(&mut self, key: &str) {
        if !self.plugins.visible || !self.plugins.can_manage() {
            return;
        }
        match key {
            "save" if self.plugins.editing() => {
                self.apply(Action::Plugins(PluginAction::SaveScript))
            }
            "all" if self.focus == Focus::PluginScriptCode => self.plugins.select_all(),
            "all" if self.plugin_field().is_some() => self.plugins.select_field = true,
            "paste" => {
                if let Some(text) = crate::platform::clipboard_get() {
                    self.plugin_paste(&text);
                }
            }
            "copy" | "cut" if self.focus == Focus::PluginScriptCode => {
                if let Some(range) = self.plugins.selection() {
                    crate::platform::clipboard_set(&self.plugins.editor_code[range]);
                    if key == "cut" {
                        self.plugins.delete_selection();
                    }
                }
            }
            "copy" | "cut" if self.plugins.select_field => {
                if let Some((field, _)) = self.plugin_field() {
                    crate::platform::clipboard_set(field);
                    if key == "cut" {
                        field.clear();
                    }
                }
            }
            _ => (),
        }
    }

    pub fn key_escape(&mut self) {
        if self.profile_panel != ProfilePanel::Closed {
            self.apply(Action::ProfilePanel(ProfilePanel::Closed));
            return;
        }
        if self.select.is_some() {
            self.select = None;
            return;
        }
        if self.image_editor.is_some() {
            self.commit_image_editor();
            return;
        }
        if self.replay_export.visible {
            self.replay_export_action(ReplayExportAction::Cancel);
            return;
        }
        if self.settings.press_key.is_some() {
            self.apply(Action::CancelRebind);
            return;
        }
        if matches!(self.focus, Focus::ThemeEditorName | Focus::ThemeEditorValue) {
            theme_editor::cancel_edit();
            self.focus = Focus::None;
            return;
        }
        if theme_editor::is_open() {
            theme_editor::apply(ThemeEditorAction::Done, self.mouse);
            self.focus = Focus::None;
            return;
        }
        if self.music.visible
            && self.replay.is_none()
            && (self.music.open || self.music.mini)
            && matches!(
                self.focus,
                Focus::None | Focus::MusicQuery | Focus::MusicDialog
            )
        {
            let next = self.music.dismiss_action();

            if matches!(
                next,
                MusicUiAction::CloseFull
                    | MusicUiAction::CloseSimilar
                    | MusicUiAction::CloseTrackMenu
                    | MusicUiAction::CancelDialog
            ) || (self.dialog == Dialog::None && !self.plugins.visible)
            {
                self.focus = Focus::None;
                self.apply(Action::Music(next));
                return;
            }
        }
        if self.dialog != Dialog::None {
            self.apply(Action::CloseDialog);
            return;
        }
        if self.focus == Focus::MusicDialog {
            self.apply(Action::Music(MusicUiAction::CancelDialog));
            return;
        }
        if self.plugins.visible {
            if self.focus == Focus::PluginValue {
                self.plugins.value_draft = None;
            } else {
                self.plugins.apply(PluginAction::Close);
            }
            self.focus = Focus::None;
            return;
        }
        if self.focus != Focus::None {
            if self.focus == Focus::Chat {
                if self.chat_editor.dismiss() {
                    return;
                }
                self.chat_editor.take();
            }
            self.focus = Focus::None;
            return;
        }
        if self.chat.has_selection() {
            self.chat.deselect();
            return;
        }
        match self.screen {
            Screen::Game => self.screen = Screen::Room,
            Screen::Room => self.screen = Screen::Game,
            Screen::Rooms
            | Screen::RoomPassword
            | Screen::CreateRoom
            | Screen::Connecting
            | Screen::Disconnected => self.exit_to_directory(),
            Screen::Home => self.quit_requested = true,
            Screen::Loader | Screen::Unsupported => {}
        }
    }

    pub fn match_chat_height(&self) -> f32 {
        if self.replay.is_some() {
            return replay_export::CHAT_HEIGHT;
        }
        let base = self.settings.chat_height.clamp(66, 400);
        if self.focus == Focus::Chat {
            base.max(self.settings.chat_focus_height.clamp(66, 400)) as f32
        } else if self.chat_hidden {
            0.
        } else {
            base as f32
        }
    }
    fn camera_chat_height(&mut self) -> f32 {
        let now = Instant::now();
        if let Some((t, h)) = self.camera_chat {
            if now - t < Duration::from_millis(250) {
                return h;
            }
        }
        let h = self.match_chat_height();
        self.camera_chat = Some((now, h));
        h
    }
    pub fn toggle_chat_height(&mut self) {
        self.chat_hidden = !self.chat_hidden;
        if !self.chat_hidden {
            self.chat.bottom();
        }
    }
    fn reset_match_chat(&mut self) {
        self.chat_editor.take();
        self.chat_hidden = false;
        self.chat_drag = None;
        self.camera_chat = None;
    }

    pub fn game_keyboard_clear(&self) -> bool {
        self.focus == Focus::None
            && self.dialog == Dialog::None
            && self.select.is_none()
            && !self.plugins.visible
            && self.image_editor.is_none()
            && !self.replay_export.visible
            && !self.updater.visible
            && !self.chat.has_selection()
    }

    pub(crate) fn set_game_input(&mut self, input: Input, elapsed: f64) {
        self.set_game_input_at(input, elapsed, None);
    }

    pub(crate) fn set_game_input_at(
        &mut self,
        input: Input,
        elapsed: f64,
        input_at: Option<Instant>,
    ) {
        self.input = input;
        let bits = input.bits();
        if bits != self.last_input_bits {
            self.input_changed_recently = true;
        }
        if self.replay.is_some()
            || !matches!(self.screen, Screen::Game | Screen::Room)
            || bits == self.last_input_bits
        {
            return;
        }
        let Some(id) = self.local else {
            return;
        };
        let event = LiveEvent::PlayerInput { input: bits };
        if let Some(host) = &self.host {
            let frame = host
                .session
                .wall_frame(elapsed)
                .saturating_add(self.live.handicap);
            if let (Some(host), Some(game)) = (&mut self.host, &mut self.game) {
                let out = host.session.schedule(game, event, id, frame, true);
                self.send_host_outputs(out);
            }
            if input_at.is_some() {
                self.input_lag_ready_at = input_at;
            }
        } else if self.online {
            if !matches!(self.live.status, JoinStatus::Connected) {
                return;
            }
            let frame = self.input_frame();
            let action_id = self.live.next_action_id;
            let sent = self.live.commands.as_ref().is_some_and(|commands| {
                commands
                    .send(NetCommand::Action(frame, action_id, event.clone()))
                    .is_ok()
            });
            if sent {
                self.live.next_action_id = action_id.wrapping_add(1);
                if let Some(local_id) = u16::try_from(id).ok() {

                    self.live.clock.predict_local(FrameRecord {
                        frame,
                        delta: 0,
                        id: local_id,
                        tick: action_id,
                        event,
                    });
                }
                if let Some(at) = input_at {
                    self.input_lag_ready_at = Some(at);
                }
            }
        } else if let Some(game) = self.game.as_mut() {
            game.set_input(id, input);
            if input_at.is_some() {
                self.input_lag_ready_at = input_at;
            }
        }
        self.last_input_bits = bits;
    }

    pub(crate) fn finish_input_presentation(&mut self, presented_at: Instant) {
        self.input_changed_recently = false;
        if let Some(input_at) = self.input_lag_ready_at.take() {
            self.input_lag_ms = Some(
                presented_at
                    .saturating_duration_since(input_at)
                    .as_secs_f32()
                    * 1000.,
            );
        }
    }
    pub fn accepts_game_keys(&self) -> bool {
        self.screen == Screen::Game && self.replay.is_none() && self.game_keyboard_clear()
    }
    pub(crate) fn playing_room(&self) -> Option<(&'static str, &Game)> {
        if !self.online
            || self.replay.is_some()
            || !matches!(self.screen, Screen::Game | Screen::Room)
            || (self.dialog != Dialog::None && self.dialog != Dialog::Settings)
            || self.plugins.visible
            || !self.match_started
        {
            return None;
        }
        let game = self
            .game
            .as_ref()
            .filter(|g| g.is_running() && g.pause_ticks() == 0)?;
        Some((if self.host.is_some() { "host" } else { "guest" }, game))
    }

    pub fn is_practice(&self) -> bool {
        !self.online && self.host.is_none() && self.replay.is_none()
    }

    pub fn key_enter(&mut self) {
        match self.focus {
            Focus::Chat => {
                if self.chat_editor.text().is_empty() {
                    self.focus = Focus::None;
                } else {
                    self.apply(Action::SendChat);
                }
            }
            Focus::Token => self.apply(Action::ConfirmJoin),
            Focus::HeaderLink => self.apply(Action::HeaderGo),
            Focus::Nickname => {
                if self.screen == Screen::Home && layout::valid_nickname(&self.nickname) {
                    self.apply(Action::Goto(Screen::Rooms));
                }
            }
            Focus::CreateName => self.focus = Focus::CreatePass,
            Focus::CreatePass => self.apply(Action::ConfirmCreateRoom),
            Focus::RoomPassword => self.apply(Action::RoomPasswordConfirm),
            Focus::KickReason => self.apply(Action::ConfirmKick),
            Focus::RoomSearch => self.focus = Focus::None,
            Focus::ProfileSearch => {
                self.focus = Focus::None;
                self.apply(Action::ProfileSearch);
            }
            Focus::FakePing => self.commit_fake_ping(),
            Focus::AuthName => self.focus = Focus::AuthKey,
            Focus::AuthKey => self.apply(Action::SaveAuthProfile),
            Focus::MusicQuery => self.apply(Action::Music(MusicUiAction::Search)),
            Focus::MusicDialog => self.apply(Action::Music(MusicUiAction::ConfirmDialog)),
            Focus::PluginValue => self.apply(Action::Plugins(PluginAction::CommitValue)),
            Focus::PluginScriptName => self.key_tab(),
            Focus::PluginScriptCode => {
                self.plugins.editor_key("Enter", false);
            }
            Focus::ThemeEditorName | Focus::ThemeEditorValue => {
                theme_editor::enter();
                self.focus = Focus::None;
            }
            Focus::ReplayFrom | Focus::ReplayTo => self.commit_export_time(),
            Focus::None => {
                if self.replay.is_none()
                    && matches!(self.screen, Screen::Game | Screen::Room)
                    && self.game_keyboard_clear()
                {
                    self.focus = Focus::Chat;
                }
            }
        }
    }

    pub fn key_tab(&mut self) {
        if self.focus == Focus::Chat && self.chat_editor.accept(self.chat_editor.selected) {
            return;
        }
        if matches!(self.focus, Focus::ReplayFrom | Focus::ReplayTo) {
            let next = if self.focus == Focus::ReplayFrom {
                ReplayExportAction::EditTo
            } else {
                ReplayExportAction::EditFrom
            };
            self.replay_export_action(next);
            return;
        }
        if self.plugins.visible {
            if self.plugins.editing() {
                self.apply(Action::Plugins(PluginAction::FocusCode));
            }
            return;
        }
        if self.replay.is_none()
            && (self.focus == Focus::Chat || self.game_keyboard_clear())
            && matches!(self.screen, Screen::Game | Screen::Room)
            && self.dialog == Dialog::None
        {
            self.focus = if self.focus == Focus::Chat {
                Focus::None
            } else {
                Focus::Chat
            };
        }
    }

    fn refresh_chat_menu(&mut self) {
        self.chat_editor.refresh(
            self.game
                .iter()
                .flat_map(|g| g.players.iter().map(|p| (p.id, p.name.as_str()))),
        );
    }
    pub(crate) fn chat_arrow(&mut self, d: i32) {
        self.chat_editor.select(d);
    }
    pub(crate) fn chat_caret(&mut self, d: i32, end: bool, extend: bool) {
        self.chat_editor.move_with_selection(d, end, extend);
    }
    pub(crate) fn chat_delete(&mut self) {
        if self.chat_editor.erase(true) {
            self.refresh_chat_menu();
        }
    }

    pub(crate) fn sync_text_edit(&mut self) {
        text_edit::sync_lite(self.focus, self.focused_text());
    }

    fn focused_text(&self) -> &str {
        match text_edit::Field::from_focus(self.focus) {
            Some(text_edit::Field::Nickname) => &self.nickname,
            Some(text_edit::Field::Token) => &self.token,
            Some(text_edit::Field::CreateName) => &self.create.name,
            Some(text_edit::Field::CreatePass) => &self.create.password,
            Some(text_edit::Field::RoomPassword) => &self.room_password,
            Some(text_edit::Field::KickReason) => &self.kick.reason,
            Some(text_edit::Field::HeaderLink) => &self.header_link,
            Some(text_edit::Field::RoomSearch) => &self.room_search,
            Some(text_edit::Field::ProfileSearch) => &self.profile_search,
            Some(text_edit::Field::FakePing) => &self.fake_ping_input,
            Some(text_edit::Field::AuthKey) => &self.auth_key_input,
            Some(text_edit::Field::AuthName) => self
                .auth_editor
                .as_ref()
                .map_or("", |editor| editor.name.as_str()),
            Some(text_edit::Field::MusicQuery) => &self.music.query,
            None => "",
        }
    }

    fn set_focused_text(&mut self, field: text_edit::Field, value: String) {
        match field {
            text_edit::Field::Nickname => self.nickname = value,
            text_edit::Field::Token => self.token = value,
            text_edit::Field::CreateName => self.create.name = value,
            text_edit::Field::CreatePass => self.create.password = value,
            text_edit::Field::RoomPassword => self.room_password = value,
            text_edit::Field::KickReason => self.kick.reason = value,
            text_edit::Field::HeaderLink => self.header_link = value,
            text_edit::Field::RoomSearch => {
                self.rooms.projection.take();
                self.room_search = value;
            }
            text_edit::Field::ProfileSearch => {
                self.profile_search = value;
                self.rank_scroll = 0.;
                self.rank_target = 0.;
            }
            text_edit::Field::FakePing => {
                self.fake_ping_input = value;
                self.commit_fake_ping();
            }
            text_edit::Field::AuthKey => self.auth_key_input = value,
            text_edit::Field::AuthName => {
                if let Some(editor) = &mut self.auth_editor {
                    editor.name = value;
                }
            }
            text_edit::Field::MusicQuery => {
                self.music.query = value;
                self.music.note_query_changed();
            }
        }
    }

    fn commit_text_edit(&mut self) {
        let Some(field) = text_edit::active_field() else {
            return;
        };
        let value = text_edit::text();
        if value != self.focused_text() {
            self.set_focused_text(field, value);
        }
    }

    pub(crate) fn text_shortcut(&mut self, action: &str, ui: &Ui) -> bool {
        if text_edit::Field::from_focus(self.focus).is_none() {
            return false;
        }
        let handled = match action {
            "all" => text_edit::select_all(),
            "copy" => text_edit::copy(),
            "cut" => text_edit::cut(ui),
            "paste" => {
                if let Some(text) = crate::platform::clipboard_get() {
                    text_edit::paste(&text, ui)
                } else {
                    false
                }
            }
            _ => false,
        };
        if handled && action != "copy" {
            self.commit_text_edit();
        }
        handled
    }

    pub(crate) fn text_caret(
        &mut self,
        dir: i32,
        to_end: bool,
        extend: bool,
        word: bool,
        ui: &Ui,
    ) -> bool {
        if text_edit::Field::from_focus(self.focus).is_none() {
            return false;
        }
        text_edit::move_caret(dir, to_end, extend, word, ui)
    }

    pub(crate) fn text_delete(&mut self, ui: &Ui) -> bool {
        if text_edit::Field::from_focus(self.focus).is_none() {
            return false;
        }
        let done = text_edit::erase(true, ui);
        if done {
            self.commit_text_edit();
        }
        done
    }

    pub(crate) fn text_double_click(&mut self) -> bool {
        if text_edit::Field::from_focus(self.focus).is_none() {
            return false;
        }
        text_edit::select_word()
    }

    pub fn key_backspace(&mut self, ui: &Ui) {
        if text_edit::Field::from_focus(self.focus).is_some() {
            if text_edit::erase(false, ui) {
                self.commit_text_edit();
            }
            return;
        }
        match self.focus {
            Focus::Chat => {
                if self.chat_editor.erase(false) {
                    self.refresh_chat_menu();
                }
            }
            Focus::MusicDialog => self.music.note_dialog_backspace(),
            Focus::PluginValue | Focus::PluginScriptName => {
                let selected = std::mem::take(&mut self.plugins.select_field);
                if let Some((field, _)) = self.plugin_field() {
                    if selected {
                        field.clear();
                    } else {
                        field.pop();
                    }
                }
            }
            Focus::PluginScriptCode => {
                self.plugins.editor_key("Backspace", false);
            }
            Focus::ThemeEditorName | Focus::ThemeEditorValue => theme_editor::backspace(),
            Focus::ReplayFrom | Focus::ReplayTo => self.replay_export.backspace(),
            _ => {}
        }
    }

    pub fn type_char(&mut self, ch: char, ui: &Ui) {
        if ch.is_control() {
            return;
        }
        if text_edit::Field::from_focus(self.focus).is_some() {
            if text_edit::insert_char(ch, ui) {
                self.commit_text_edit();
            }
            return;
        }
        match self.focus {
            Focus::Chat => {
                if self.chat_editor.insert(ch) {
                    self.refresh_chat_menu();
                }
            }
            Focus::MusicDialog => self.music.note_dialog_char(ch),
            Focus::PluginValue | Focus::PluginScriptName => {
                let selected = std::mem::take(&mut self.plugins.select_field);
                if let Some((field, max)) = self.plugin_field() {
                    if selected {
                        field.clear();
                    }
                    if field.chars().count() < max {
                        field.push(ch);
                    }
                }
            }
            Focus::PluginScriptCode => self.plugins.type_code_char(ch),
            Focus::ThemeEditorName | Focus::ThemeEditorValue => theme_editor::type_char(ch),
            Focus::ReplayFrom | Focus::ReplayTo => self.replay_export.type_char(ch),
            _ => {}
        }
    }

    pub fn rebind_key(&mut self, name: &str) {
        let Some(index) = self.settings.press_key.take() else {
            return;
        };
        if index >= self.settings.bindings.len() {
            return;
        }

        for (other, list) in self.settings.bindings.iter_mut().enumerate() {
            if other != index {
                list.retain(|key| key != name);
            }
        }
        let keys = &mut self.settings.bindings[index];
        keys.retain(|key| key != name);
        keys.push(name.to_string());
        self.save_settings();
    }

    pub fn refresh_rooms(&mut self) {
        let now = Instant::now();
        if room_refresh_blocked(
            self.rooms.refresh_in_flight,
            self.rooms.refresh_allowed_at,
            now,
        ) {
            return;
        }
        self.rooms.status = RoomsStatus::Loading;
        self.rooms.refresh_in_flight = true;

        self.rooms.refresh_allowed_at = Some(now + ROOM_REFRESH_MIN_INTERVAL);
        self.rooms.rate_limit_until = None;

        let (sender, receiver) = mpsc::channel();
        self.rooms.receiver = Some(receiver);
        std::thread::spawn(move || {
            let api = HaxballApi::new();
            match api.room_list() {
                Ok(rooms) => {
                    let _ = sender.send(RoomsMessage::Rooms(rooms));
                }
                Err(error) => {
                    let (rate_limited, retry_after) = match &error {
                        ProtoError::RateLimited { retry_after } => (true, *retry_after),
                        _ => (false, None),
                    };
                    let _ = sender.send(RoomsMessage::Error {
                        message: error.to_string(),
                        rate_limited,
                        retry_after,
                    });
                }
            }
        });
    }

    fn load_room_auxiliary_data(&mut self) {
        if self.rooms.aux_requested {
            return;
        }

        self.rooms.aux_requested = true;
        let (aux_sender, aux_receiver) = mpsc::channel();
        self.rooms.aux_receiver = Some(aux_receiver);
        std::thread::spawn(move || {
            let api = HaxballApi::new();
            if let Ok(geo) = api.geo() {
                let _ = aux_sender.send(RoomsAuxMessage::Geo(geo));
            }
            if let Ok(Some(notice)) = api.notice() {
                let _ = aux_sender.send(RoomsAuxMessage::Notice(notice));
            }
        });
    }

    fn poll_rooms(&mut self) {
        let list_message = self
            .rooms
            .receiver
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match list_message {
            Some(Ok(RoomsMessage::Rooms(rooms))) => {
                self.rooms.projection.take();
                self.rooms.rooms = rooms;
                self.rooms.status = RoomsStatus::Ready;
                self.rooms.refresh_in_flight = false;
                self.rooms.rate_limit_until = None;
                self.rooms.rate_limit_failures = 0;
                self.rooms.receiver = None;
                self.rooms.selected = None;
                self.rooms.scroll = 0.0;
                self.rooms.scroll_target = 0.0;
                self.load_room_auxiliary_data();
            }
            Some(Ok(RoomsMessage::Error {
                message,
                rate_limited,
                retry_after,
            })) => {
                self.rooms.status = RoomsStatus::Error(message);
                self.rooms.refresh_in_flight = false;
                self.rooms.receiver = None;
                if rate_limited {
                    self.rooms.rate_limit_failures =
                        self.rooms.rate_limit_failures.saturating_add(1);
                    let wait = retry_after.unwrap_or_else(|| {
                        room_rate_limit_backoff(self.rooms.rate_limit_failures)
                    });
                    let now = Instant::now();
                    let retry_at = now + wait;
                    let minimum_at = self.rooms.refresh_allowed_at.unwrap_or(now);
                    let retry_at = retry_at.max(minimum_at);
                    self.rooms.rate_limit_until = Some(retry_at);
                    self.rooms.refresh_allowed_at = Some(retry_at);
                } else {
                    self.rooms.rate_limit_until = None;
                    self.rooms.rate_limit_failures = 0;
                }
            }
            Some(Err(TryRecvError::Empty)) | None => {}
            Some(Err(TryRecvError::Disconnected)) => {
                if self.rooms.refresh_in_flight {
                    self.rooms.status = RoomsStatus::Error("room list thread stopped".into());
                    self.rooms.refresh_in_flight = false;
                }
                self.rooms.receiver = None;
            }
        }

        let aux_message = self
            .rooms
            .aux_receiver
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match aux_message {
            Some(Ok(RoomsAuxMessage::Geo(geo))) => {

                if self.settings.location_override.is_none() && !geo.country.is_empty() {
                    self.country = geo.country.to_ascii_lowercase();
                    self.save_settings();
                }
                self.rooms.projection.take();
                self.rooms.geo = geo;
            }
            Some(Ok(RoomsAuxMessage::Notice(notice))) => {
                if self.notice_dismissed.as_deref() != Some(notice.as_str()) {
                    self.notice = Some(notice);
                }
            }
            Some(Err(TryRecvError::Disconnected)) => self.rooms.aux_receiver = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
    }

    fn start_join(&mut self, index: usize) {
        let Some(room) = self.rooms.rooms.get(index) else {
            return;
        };
        let room_id = room.id.clone();
        self.start_join_id(room_id, "");
    }

    fn start_join_id(&mut self, room_id: String, recaptcha: &str) {
        if self.captcha_active {
            self.cancel_captcha();
        }

        let password = self.live.password.take().filter(|(id, _)| id == &room_id);
        self.leave_online();
        self.live.password = password;
        self.pending_host = None;
        self.captcha_sitekey.clear();
        self.captcha_cf_sitekey = None;
        self.captcha_error = None;
        self.pending_join_code = Some(room_id.clone());

        self.reset_match_chat();
        self.reset_timing();
        let mut options = JoinOptions::new(room_id);
        options.auth_key = self.auth_key.as_ref().map(|key| key.signer());
        options.password = self
            .live
            .password
            .as_ref()
            .map(|(_, password)| password.clone());
        options.player_name = self.nickname.clone();
        options.avatar = crate::content::local_storage::get("avatar");
        options.country = self.country.clone();
        options.recaptcha = recaptcha.to_string();
        self.live.status = JoinStatus::Connecting;
        let (sender, receiver) = mpsc::channel();
        let (commands, command_rx) = mpsc::channel::<NetCommand>();
        self.live.receiver = Some(receiver);
        self.live.commands = Some(commands);

        std::thread::spawn(move || {
            let mut client = match NetClient::join_with_retry(&options, |status, attempt, delay| {
                sender
                    .send(Ok(NetEvent::SignallingRetry { status, attempt }))
                    .is_ok()
                    && matches!(
                        command_rx.recv_timeout(delay),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
            }) {
                Ok(client) => client,
                Err(NetError::GatewayUnavailable(code)) => {
                    let _ = sender.send(Err(JoinFailure::Gateway(code)));
                    return;
                }
                Err(NetError::Rejected(4101)) if options.password.is_none() => {
                    let _ = sender.send(Err(JoinFailure::PasswordRequired));
                    return;
                }
                Err(NetError::CaptchaRequired(challenge)) => {
                    let _ = sender.send(Err(JoinFailure::Captcha(challenge)));
                    return;
                }
                Err(error) => {
                    let _ = sender.send(Err(JoinFailure::Error(error.to_string())));
                    return;
                }
            };
            let mut pending = None;
            loop {
                loop {
                    match pending.take().map_or_else(|| command_rx.try_recv(), Ok) {
                        Ok(NetCommand::Chat(action_id, text)) => {
                            if let Err(e) = client.send_action_with_id(
                                0,
                                action_id,
                                LiveEvent::PlayerChat { message: text },
                            ) {
                                let _ = sender.send(Err(JoinFailure::Error(e.to_string())));
                                client.close();
                                return;
                            }
                        }
                        Ok(NetCommand::Action(frame, action_id, event)) => {
                            let predicted = matches!(
                                &event,
                                LiveEvent::PlayerInput { .. } | LiveEvent::Pause { .. }
                            )
                            .then(|| event.clone());
                            match client.send_action_with_id(frame, action_id, event) {
                                Ok(()) => {
                                            if let (Some(id), Some(event)) = (client.local_id, predicted) {
                                        let _ = sender.send(Ok(NetEvent::LocalPrediction(
                                            FrameRecord {
                                                frame,
                                                delta: 0,
                                                tick: action_id,
                                                id,
                                                event,
                                            },
                                        )));
                                    }
                                }
                                Err(e) => {
                                    let _ = sender.send(Err(JoinFailure::Error(e.to_string())));
                                    client.close();
                                    return;
                                }
                            }
                        }
                        Ok(NetCommand::Close) | Err(TryRecvError::Disconnected) => {
                            client.close();
                            return;
                        }
                        Err(TryRecvError::Empty) => break,
                    }
                }
                match client.poll(Duration::ZERO) {
                    Ok(events) => {
                        for event in events {
                            let terminal =
                                matches!(&event, NetEvent::Closed(_) | NetEvent::KickBan { .. });
                            if sender.send(Ok(event)).is_err() || terminal {
                                client.close();
                                return;
                            }
                        }
                    }
                    Err(error) => {
                        let _ = sender.send(Err(JoinFailure::Error(error.to_string())));
                        break;
                    }
                }
                // Sleeps up to 1 ms, but an input wakes the thread at once.
                match command_rx.recv_timeout(Duration::from_millis(1)) {
                    Ok(command) => pending = Some(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            client.close();
        });
    }

    fn poll_join(&mut self) {
        loop {
            let received = match &self.live.receiver {
                Some(receiver) => receiver.try_recv(),
                None => return,
            };
            match received {
                Ok(Ok(event)) => self.handle_net_event(event),
                Ok(Err(JoinFailure::Gateway(code))) => {

                    let id = self.pending_join_code.take();
                    self.disconnect(NetError::GatewayUnavailable(code).to_string());
                    self.pending_join_code = id;
                    break;
                }
                Ok(Err(JoinFailure::PasswordRequired)) => {
                    self.live.status = JoinStatus::Idle;
                    self.live.receiver = None;
                    self.live.commands = None;
                    self.room_password.clear();
                    self.screen = Screen::RoomPassword;
                    self.focus = Focus::RoomPassword;
                    self.dialog = Dialog::None;
                    break;
                }
                Ok(Err(JoinFailure::Captcha(challenge))) => {
                    self.live.status = JoinStatus::Idle;
                    self.live.receiver = None;
                    self.live.commands = None;
                    self.open_captcha(challenge);
                    break;
                }
                Ok(Err(JoinFailure::Error(error))) => {
                    self.transport_ended(error);
                    self.live.status = JoinStatus::Error(self.disconnected_reason.clone());
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if matches!(
                        self.screen,
                        Screen::Connecting | Screen::Game | Screen::Room
                    ) {
                        self.transport_ended("Se cerró la conexión con el anfitrión de la sala.".into());
                    }
                    self.live.receiver = None;
                    self.live.commands = None;
                    break;
                }
            }
        }
    }

    fn open_captcha(&mut self, challenge: hb_net::CaptchaChallenge) {
        let headless = self.pending_host.is_some();
        self.captcha_headless = headless;
        self.captcha_sitekey = challenge.sitekey.clone();
        self.captcha_cf_sitekey = challenge.cf_sitekey.clone();
        self.captcha_error = None;
        self.token.clear();
        self.live.status = JoinStatus::Idle;
        self.dialog = Dialog::JoinInfo;
        self.screen = Screen::Rooms;

        self.captcha_token_cache = None;
        if headless {
            self.headless_token = None;
            crate::content::local_storage::remove("pandaHeadlessToken");
        }

        let kind = if headless {
            CaptchaKind::HeadlessToken
        } else if !challenge.sitekey.is_empty() {
            CaptchaKind::Recaptcha(challenge.sitekey)
        } else if let Some(sitekey) = challenge.cf_sitekey {
            CaptchaKind::Turnstile(sitekey)
        } else {
            self.captcha_active = false;
            self.captcha_error = Some("el servidor no envió una clave de verificación".into());
            self.focus = Focus::Token;
            return;
        };

        let (sender, receiver) = mpsc::channel();
        match captcha::solve(kind, sender) {
            Ok(session) => {
                self.captcha_receiver = Some(receiver);
                self.captcha_cancel = Some(session.cancel);
                self.captcha_active = true;
                self.focus = Focus::None;
            }
            Err(error) => {
                self.captcha_receiver = None;
                self.captcha_cancel = None;
                self.captcha_active = false;
                self.captcha_error = Some(error);
                self.focus = Focus::Token;
            }
        }
    }

    fn poll_captcha(&mut self) {
        let Some(receiver) = self.captcha_receiver.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(token)) => {
                self.captcha_cancel = None;
                self.captcha_active = false;
                self.captcha_error = None;
                let headless = self.captcha_headless;
                self.captcha_headless = false;
                if headless {
                    crate::content::local_storage::set("pandaHeadlessToken", &token);
                    self.headless_token = Some(token.clone());
                    self.start_host_with_headless(&token);
                    return;
                }
                self.captcha_token_cache = Some((token.clone(), Instant::now()));
                self.token.clear();
                self.retry_after_captcha(&token);
            }
            Ok(Err(error)) => {
                self.captcha_cancel = None;
                self.captcha_active = false;
                self.captcha_headless = false;
                self.captcha_error = Some(error.clone());
                self.toast(error);
            }
            Err(TryRecvError::Empty) => self.captcha_receiver = Some(receiver),
            Err(TryRecvError::Disconnected) => {
                self.captcha_cancel = None;
                self.captcha_active = false;
                self.captcha_headless = false;
                let error = "se cerró la ventana de verificación".to_string();
                self.captcha_error = Some(error.clone());
                self.toast(error);
            }
        }
    }

    fn retry_after_captcha(&mut self, token: &str) {
        if self.pending_host.is_some() {
            if self.captcha_headless {
                self.captcha_headless = false;
                self.start_host_with_headless(token);
            } else {
                self.start_host(token);
            }
            return;
        }
        if let Some(code) = self.pending_join_code.clone() {
            self.start_join_id(code, token);
        } else if let Some(index) = self.rooms.selected {
            if let Some(room) = self.rooms.rooms.get(index) {
                let id = room.id.clone();
                self.start_join_id(id, token);
            } else {
                return;
            }
        } else {
            return;
        }
        self.screen = Screen::Connecting;
        self.dialog = Dialog::None;
        self.focus = Focus::None;
        self.connecting_log.clear();
        self.connecting_log.push("Conectando...".into());
    }

    fn cancel_captcha(&mut self) {
        if let Some(cancel) = self.captcha_cancel.take() {
            let _ = cancel.send(());
        }
        self.captcha_receiver = None;
        self.captcha_active = false;
        self.captcha_headless = false;
        self.captcha_error = None;
        self.pending_host = None;
        self.pending_join_code = None;
        self.live.password = None;
        self.room_password.clear();
    }

    fn start_host(&mut self, recaptcha: &str) {
        let headless = self.headless_token.clone().unwrap_or_default();
        self.start_host_with(recaptcha, headless, HostLink::start);
    }

    fn start_host_with_headless(&mut self, headless: &str) {
        self.start_host_with("", headless.to_string(), HostLink::start);
    }

    fn start_host_with(
        &mut self,
        recaptcha: &str,
        headless_token: String,
        connect: impl FnOnce(HostOptions) -> HostLink,
    ) {
        let Some(launch) = self.pending_host.clone() else {
            return;
        };
        if recaptcha.is_empty() {
            self.captcha_sitekey.clear();
            self.captcha_cf_sitekey = None;
            self.captcha_error = None;
        }

        let mut game = Game::classic().expect("bundled Classic stadium");
        let mut session = HostSession::new(
            &mut game,
            launch.name.clone(),
            self.nickname.clone(),
            launch.password.clone(),
            launch.max_players,
            !launch.unlisted,
            self.country.clone(),
            crate::content::local_storage::get("avatar"),
        );
        let coords = self.room_coordinates();
        session.coordinates = (coords.0 as f32, coords.1 as f32);
        let options = HostOptions {
            recaptcha: recaptcha.to_string(),
            headless_token,
            version: 9,
            max_players: launch.max_players.saturating_sub(1).max(1),
            password: launch.password.clone(),
        };
        self.leave_online();
        self.reset_match_chat();
        self.reset_timing();
        let link = connect(options);
        self.host = Some(HostRuntime {
            session,
            link,
            clients: BTreeMap::new(),
            launch: launch.clone(),
            room_id: String::new(),
            token: String::new(),
            last_metadata: Vec::new(),
        });
        self.match_view = Default::default();
        self.game = Some(game);
        self.local = Some(0);
        self.online = true;
        self.match_started = false;
        self.last_input_bits = 0;
        self.room.name = launch.name;
        self.room.time_limit = 3;
        self.room.score_limit = 3;
        self.room.listed = !launch.unlisted;
        self.room.locked = false;
        self.room.admin = true;
        self.room.link = String::new();
        self.screen = Screen::Connecting;
        self.dialog = Dialog::None;
        self.focus = Focus::None;
        self.connecting_log.clear();
        self.connecting_log.push("Creando sala...".into());
        self.last_frame = Instant::now();
        self.accumulator = 0.0;
    }

    fn poll_host(&mut self) {
        let mut events = Vec::new();
        if let Some(host) = &self.host {
            while let Ok(event) = host.link.events.try_recv() {
                events.push(event);
            }
        }
        for event in events {
            self.handle_host_event(event);
        }
    }

    fn send_host_outputs(&mut self, outputs: Vec<HostOut>) {
        let Some(host) = &self.host else {
            return;
        };
        for output in outputs {
            match output {
                HostOut::Send {
                    client_id,
                    channel,
                    data,
                } => {
                    let _ = host.link.commands.send(HostCommand::Send {
                        client_id,
                        channel,
                        data,
                    });
                }
                HostOut::Broadcast { channel, data } => {
                    for &client_id in host.clients.values() {
                        let _ = host.link.commands.send(HostCommand::Send {
                            client_id,
                            channel,
                            data: data.clone(),
                        });
                    }
                }
            }
        }
    }

    fn flush_host_activity(&mut self) {
        use hb_proto::host::HostActivity;
        let activity = self
            .host
            .as_mut()
            .map(|h| h.session.take_activity())
            .unwrap_or_default();
        for item in activity {
            match item {
                HostActivity::Action(record) => {
                    self.drop_kicked_peer(&record);
                    self.record_event(record.frame, record.id, &record.event);
                    self.notify_live_event(record.id.into(), record.event);
                }
                HostActivity::Effect(frame, event) => self.match_effects(frame, vec![event]),
            }
        }
    }

    fn current_room_state(&self) -> Option<ProtoRoomState> {
        let game = self.game.as_ref()?;
        if let Some(host) = &self.host {
            return Some(host.session.room_state(game));
        }
        self.online
            .then(|| crate::sim::room_from_game(game, self.live.name.clone()))
    }

    fn recorder_frame(&self) -> u32 {
        if let Some(host) = &self.host {
            host.session.frame
        } else {
            self.live.clock.frame
        }
    }

    fn recording_failed(&mut self, error: std::io::Error) {
        self.recorder = None;
        self.room.recording = false;
        self.toast(format!("Recording stopped: {error}"));
    }

    fn record_event(&mut self, frame: u32, id: u16, event: &LiveEvent) {
        if let Some(recorder) = &mut self.recorder {
            if let Err(e) = recorder.event(frame, id, event) {
                self.recording_failed(e);
            }
        }
    }

    fn record_goals(&mut self, frame: u32) {
        let events: Vec<_> = self
            .game
            .as_mut()
            .map(|game| game.drain_events().into_iter().collect())
            .unwrap_or_default();
        self.match_effects(frame, events);
    }

    fn match_effects(&mut self, frame: u32, events: Vec<hb_core::GameEvent>) {
        if events.is_empty() {
            return;
        }
        let room = self.plugin_room_snapshot();
        let local = self
            .local
            .filter(|_| self.online && self.replay.is_none() && !self.nickname.trim().is_empty());
        let local_team = local
            .and_then(|id| self.game.as_ref()?.player(id))
            .map_or(Team::Spectator, |p| p.team);
        let now = self.loader_start.elapsed().as_secs_f64() * 1000.;
        for event in events {
            match event {
                hb_core::GameEvent::Goal { team, .. } => {
                    self.plugins.call_hook(
                        "onTeamGoal",
                        &[serde_json::json!(panda_team_id(team))],
                        &room,
                    );
                    if local.is_some_and(|id| {
                        self.observations
                            .goal(&mut self.stats, now, id, local_team, team)
                    }) {
                        self.save_observations(true);
                    }
                    let team_id = match team {
                        Team::Red => 2,
                        Team::Blue => 1,
                        Team::Spectator => 0,
                    };
                    if let Some(recorder) = &mut self.recorder {
                        if let Err(e) = recorder.goal(frame, team_id) {
                            self.recording_failed(e);
                        }
                    }
                    self.play_sfx(crate::content::sfx::Sfx::Goal);
                }
                hb_core::GameEvent::Kick { player, velocity } => {
                    let team = self
                        .game
                        .as_ref()
                        .and_then(|g| g.player(player))
                        .map_or(Team::Spectator, |p| p.team);
                    if local.is_some_and(|id| {
                        self.observations
                            .kick(&mut self.stats, now, id, player, team)
                    }) {
                        self.save_observations(false);
                    }
                    let mut data = panda_player(&room, player);
                    if let Some(o) = data.as_object_mut() {
                        o.insert(
                            "kickVelocity".into(),
                            serde_json::json!({"x":velocity.x,"y":velocity.y}),
                        );
                    }
                    self.plugins.call_hook("onPlayerBallKick", &[data], &room);
                    self.play_sfx(crate::content::sfx::Sfx::Kick);
                }
                hb_core::GameEvent::Reset => {
                    self.plugins.call_hook("onPositionsReset", &[], &room);
                }
                hb_core::GameEvent::MatchEnd { team } => {
                    let winner = serde_json::json!(panda_team_id(team));
                    self.plugins
                        .call_hook("onTeamVictory", std::slice::from_ref(&winner), &room);
                    if local.is_some()
                        && self
                            .observations
                            .end(&mut self.stats, now, local_team, team)
                    {
                        self.save_observations(true);
                    }
                }
                hb_core::GameEvent::BallOut => {}
            }
        }
        self.apply_plugin_actions();
    }

    fn stop_recording(&mut self) {
        let Some(recorder) = self.recorder.take() else {
            return;
        };
        let mut replay = recorder.finish(self.recorder_frame());
        match save_replay(&mut replay) {
            Ok(path) => self.toast(format!("Replay saved to {}", path.display())),
            Err(error) => self.toast(format!("Could not save replay: {error}")),
        }
    }

    fn reset_team(&mut self, team: Team) {
        let ids: Vec<u32> = self
            .game
            .as_ref()
            .map(|game| {
                game.players
                    .iter()
                    .filter(|player| player.team == team)
                    .map(|player| player.id)
                    .collect()
            })
            .unwrap_or_default();
        for id in ids {
            self.room_event(
                LiveEvent::PlayerTeamChange {
                    id: id as i32,
                    team: Team::Spectator,
                },
                0,
                false,
            );
        }
    }

    fn host_schedule(&mut self, event: LiveEvent, actor: u32, delay: bool) {
        let Some(frame) = self.host.as_ref().map(|host| {
            host.session
                .frame
                .saturating_add(if delay { self.live.handicap } else { 0 })
        }) else {
            return;
        };
        let outputs = if let (Some(host), Some(game)) = (&mut self.host, &mut self.game) {
            host.session.schedule(game, event, actor, frame, delay)
        } else {
            Vec::new()
        };
        self.send_host_outputs(outputs);
        self.sync_room();
        self.refresh_host_metadata();
    }

    fn refresh_host_metadata(&mut self) {
        let Some(metadata) = self.host.as_ref().and_then(|host| {
            self.game
                .as_ref()
                .and_then(|game| host.session.room_metadata(game))
        }) else {
            return;
        };
        if let Some(host) = &mut self.host {
            if host.last_metadata == metadata {
                return;
            }
            host.last_metadata = metadata.clone();
            let _ = host.link.commands.send(HostCommand::SetState(metadata));
        }
    }

    fn handle_host_event(&mut self, event: HostNetEvent) {
        match event {
            HostNetEvent::Started => {}
            HostNetEvent::CaptchaRequired(challenge) => {
                self.leave_online();
                self.open_captcha(challenge);
            }
            HostNetEvent::Failed(error) => self.disconnect(error),
            HostNetEvent::RoomId(id) => {
                self.profiles.request_room_tags(&self.nickname);
                self.pending_host = None;
                let password = self
                    .host
                    .as_ref()
                    .map(|host| host.launch.password.is_some())
                    .unwrap_or(false);
                self.room.link = invite_link(&id, password);
                if let Some(host) = &mut self.host {
                    host.room_id = id.clone();
                }
                self.publish_plugin_room();
                self.connecting_log.clear();
                self.screen = Screen::Room;
                self.dialog = Dialog::None;
                self.focus = Focus::None;
                self.chat.clear();
                self.push_controls();
                self.refresh_host_metadata();
                if let Some(host) = &self.host {
                    let _ = host.link.commands.send(HostCommand::SetPaused(false));
                }
            }
            HostNetEvent::Token(token) => {
                if let Some(host) = &mut self.host {
                    host.token = token;
                }
            }
            HostNetEvent::PeerConnected(client_id) => {
                if let Some(host) = &self.host {
                    let data = crate::host::accept_challenge();
                    let _ = host.link.commands.send(HostCommand::Send {
                        client_id,
                        channel: 0,
                        data,
                    });
                }
            }
            HostNetEvent::PeerMessage { client_id, message } => {
                self.handle_host_message(client_id, message);
            }
            HostNetEvent::PeerClosed(client_id) => {
                let mut outputs = Vec::new();
                if let (Some(host), Some(game)) = (&mut self.host, &mut self.game) {
                    if let Some((id, _)) = host
                        .clients
                        .iter()
                        .find(|(_, cid)| **cid == client_id)
                        .map(|(id, cid)| (*id, *cid))
                    {
                        host.clients.remove(&id);
                        outputs = host.session.leave_peer(game, id);
                    }
                }
                self.send_host_outputs(outputs);
                self.refresh_host_metadata();
            }
            HostNetEvent::PeerRejected { client_id, reason } => {
                self.push_notice(format!("Peer {client_id} rejected ({reason})."));
            }
            HostNetEvent::Closed(reason) => self.disconnect(reason),
        }
    }

    fn handle_host_message(&mut self, client_id: u32, message: ClientMessage) {
        match message {
            ClientMessage::AcceptReply { extra, .. } => {
                if self
                    .host
                    .as_ref()
                    .is_some_and(|h| h.clients.values().any(|&cid| cid == client_id))
                {
                    return;
                }
                let Some((name, country, avatar)) = crate::host::parse_identity(&extra) else {
                    if let Some(host) = &self.host {
                        let _ = host.link.commands.send(HostCommand::DropPeer {
                            client_id,
                            reason: Some(4100),
                        });
                    }
                    return;
                };
                let mut outputs = Vec::new();
                let mut data = None;
                if let (Some(host), Some(game)) = (&mut self.host, &mut self.game) {
                    let (id, out) = host.session.join_peer(game, name, country, avatar);
                    outputs = out;
                    host.clients.insert(id, client_id);
                    data = Some(host.session.full_state(game, id));
                }

                if let Some(host) = &self.host {
                    for out in outputs {
                        if let HostOut::Broadcast { channel, data } = out {
                            for &other in host.clients.values().filter(|&&cid| cid != client_id) {
                                let _ = host.link.commands.send(HostCommand::Send {
                                    client_id: other,
                                    channel,
                                    data: data.clone(),
                                });
                            }
                        }
                    }
                    if let Some(data) = data {
                        let _ = host.link.commands.send(HostCommand::Send {
                            client_id,
                            channel: 0,
                            data,
                        });
                    }
                }
                self.refresh_host_metadata();
            }
            ClientMessage::Action {
                frame,
                action_id,
                event,
            } => {
                let actor = self.host.as_ref().and_then(|host| {
                    host.clients
                        .iter()
                        .find(|(_, cid)| **cid == client_id)
                        .map(|(id, _)| *id)
                });
                let Some(actor) = actor else {
                    return;
                };

                if let LiveEvent::PlayerChat { message } = &event {
                    if !self.allow_chat(actor, message) {
                        return;
                    }
                }
                let outputs = if let (Some(host), Some(game)) = (&mut self.host, &mut self.game) {
                    host.session
                        .apply_client_action(game, actor, frame, action_id, event)
                } else {
                    Vec::new()
                };

                self.send_host_outputs(outputs);
                self.refresh_host_metadata();
            }
            ClientMessage::Ping { timestamp, value } => {
                if let Some(host) = &mut self.host {
                    if let Some((id, _)) = host.clients.iter().find(|(_, cid)| **cid == client_id) {
                        if let Some(player) = host.session.players.get_mut(id) {
                            player.ping = value;
                        }
                    }
                    let elapsed = host.session.frame_time();
                    let reply = hb_proto::encode_host_message(&hb_proto::HostMessage::PingData {
                        sent: elapsed,
                        received: timestamp,
                    })
                    .unwrap_or_default();
                    let _ = host.link.commands.send(HostCommand::Send {
                        client_id,
                        channel: 2,
                        data: reply,
                    });
                }
            }
        }
    }

    fn advance_replay(&mut self, dt: f64) {
        let Some(playback) = &mut self.replay else {
            return;
        };
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let effects = playback.advance(game, dt);
        if game.is_running() {
            crate::sim::replay_view(game, &mut self.live.projected, playback.fraction());
        } else {
            self.live.projected = None;
        }
        for effect in effects {
            match effect {
                playback::Effect::Notice(text) => self.push_notice(text),
                playback::Effect::PlayerChat(name, message) => self.player_chat(&name, &message),
                playback::Effect::Announcement {
                    message,
                    color,
                    style,
                    ln,
                } => self.announcement(message, color, style, ln),
                playback::Effect::Sound(sfx) => self.play_sfx(sfx),
            }
        }
    }

    fn reset_timing(&mut self) {
        self.live.handicap = 0;
        self.live.sent_typing = false;
        self.live.typing_at = None;
        self.live.extrapolation = crate::content::local_storage::get("extrapolation")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0)
            .clamp(-200, 1000) as f64
            * 0.06;
        self.live.rtt_ms = 0;
        self.live.ping_history.clear();
        self.input_lag_ms = None;
        self.input_lag_ready_at = None;
    }
    fn estimated_frame(&self) -> f64 {
        self.live
            .estimate
            .map_or(f64::from(self.live.clock.frame), |(f, at)| {
                f + at.elapsed().as_secs_f64() * 60.
            })
    }
    fn input_frame(&self) -> u32 {
        self.live
            .clock
            .frame
            .saturating_add(
                (self.estimated_frame() - f64::from(self.live.clock.frame)).clamp(0., 120.) as u32,
            )
            .saturating_add(self.live.handicap)
    }
    fn advance_online(&mut self) {

        for _ in 0..120 {
            while let Some(record) = self.live.clock.pop_current() {
                self.apply_live_frame(record);
                if !self.online {
                    return;
                }
            }
            let frame = self.live.clock.frame;
            if !self.live.clock.advance() {
                break;
            }
            if let Some(game) = self.game.as_mut() {
                game.tick();
                self.match_started = game.is_running();
                if !self.match_started {
                    self.screen = Screen::Room;
                }
            }
            self.record_goals(frame);
        }
    }

    fn apply_live_frame(&mut self, record: FrameRecord) {

        if !self
            .game
            .as_ref()
            .is_some_and(|g| crate::sim::allows_event(g, record.id.into(), &record.event))
        {
            return;
        }
        let self_leave = self.removal_reason(record.id, &record.event);
        if let LiveEvent::Raw { data } = &record.event {
            if let (Some(expected), Some(room)) = (data.get(..4), self.current_room_state()) {
                let mismatch = hb_proto::host::room_hash(&room) != expected;
                if mismatch != self.live.desynced {
                    self.live.desynced = mismatch;
                    self.room_event(LiveEvent::PlayerAvatar { enabled: mismatch }, 0, false);
                }
            }
        }
        self.record_event(record.frame, record.id, &record.event);
        if let LiveEvent::PlayerInput { input } = &record.event {

            if let Some(game) = &mut self.game {
                game.set_input(record.id.into(), Input::from_bits(*input));
            }
            return;
        }

        self.notify_live_event(record.id as u32, record.event.clone());
        if let Some(game) = &mut self.game {
            crate::sim::apply_frame(game, &record);
            self.match_started = game.is_running();
            self.room.admin = self
                .local
                .and_then(|id| game.player(id))
                .is_some_and(|p| p.is_admin);
            self.room.locked = game.teams_locked;
            self.room.score_limit = game.score_limit as usize;
            self.room.time_limit = game.time_limit_minutes as usize;
            if matches!(record.event, LiveEvent::GameStart) {
                self.screen = Screen::Game;
            }
            if !self.match_started {
                self.screen = Screen::Room;
            }
        }
        if let Some(reason) = self_leave {
            self.disconnect(reason);
        }
    }

    fn removal_reason(&self, actor: u16, event: &LiveEvent) -> Option<String> {
        let LiveEvent::PlayerLeave { id, reason, banned } = event else {
            return None;
        };
        let g = self.game.as_ref()?;
        if self.local != Some(u32::try_from(*id).ok()?)
            || !crate::sim::allows_event(g, actor.into(), event)
        {
            return None;
        }
        Some(if reason.is_none() && !*banned {
            "The peer closed the connection.".into()
        } else {
            kick_message(
                *banned,
                reason.as_deref().unwrap_or(""),
                g.player(actor.into()).map(|p| p.name.as_str()),
            )
        })
    }

    fn transport_ended(&mut self, fallback: String) {
        let reason = self
            .live
            .clock
            .received()
            .find_map(|r| self.removal_reason(r.id, &r.event))
            .unwrap_or(fallback);
        self.disconnect(reason);
    }
    fn disconnect(&mut self, reason: String) {
        self.release_room(true);
        self.pending_host = None;
        self.pending_join_code = None;
        self.disconnected_reason = reason;
        self.screen = Screen::Disconnected;
        self.dialog = Dialog::None;
        self.focus = Focus::None;
    }

    fn handle_net_event(&mut self, event: NetEvent) {
        match event {
            NetEvent::SignallingRetry { status, attempt } => {
                self.connecting_log
                    .push(format!("HTTP {status} · Reintentando ({attempt}/3)…"));
            }
            NetEvent::Connected => {
                self.live.status = JoinStatus::Connected;
            }
            NetEvent::ChannelOpen(_) => {}
            NetEvent::FullState(state) => {

                let held = if self.accepts_game_keys() {
                    self.input
                } else {
                    Input::default()
                };
                self.observations = Default::default();
                self.live.status = JoinStatus::Connected;
                let game = crate::sim::game_from_room(&state.room);
                self.match_started = game.is_running();
                self.local = game
                    .players
                    .iter()
                    .find(|player| player.id == state.local_id as u32)
                    .map(|player| player.id);
                self.match_view = Default::default();
                self.game = Some(game);
                self.room.name = state.room.name.clone().unwrap_or_default();
                self.room.admin = self
                    .local
                    .and_then(|id| self.game.as_ref()?.player(id))
                    .is_some_and(|p| p.is_admin);
                self.room.locked = state.room.teams_locked;
                self.room.score_limit = state.room.score_limit.max(0) as usize;
                self.room.time_limit = state.room.time_limit.max(0) as usize;
                self.screen = if self.match_started {
                    Screen::Game
                } else {
                    Screen::Room
                };
                self.dialog = Dialog::None;
                self.focus = Focus::None;
                self.online = true;
                self.input = if self.match_started {
                    held
                } else {
                    Input::default()
                };
                self.live.clock = hb_proto::timeline::Timeline::new(
                    state.frame,
                    state.tick,
                    state.lead,
                    state.frames,
                );
                self.live.estimate = Some((f64::from(state.frame) + 10., Instant::now()));

                if let Some(id) = self.pending_join_code.take() {
                    self.room.link = invite_link(&id, false);
                    self.profiles.request_room_tags(&self.nickname);
                }
                self.live.password = None;
                self.live.name = state.room.name.clone();
                self.live.desynced = false;
                self.live.projected = None;
                self.last_input_bits = self
                    .game
                    .as_ref()
                    .and_then(|g| g.player(state.local_id.into()))
                    .map_or(0, |p| p.input.bits());
                self.accumulator = 0.0;
                self.last_frame = Instant::now();
                self.chat.clear();
                self.push_controls();
            }
            NetEvent::Frame(r) => self.live.clock.receive(r),

            NetEvent::LocalPrediction(r) => self.live.clock.predict_local(r),
            NetEvent::Clock { frame, count } => self.live.clock.clock(frame, count),
            NetEvent::Estimate { frame, at, rtt_ms } => {
                self.live.estimate = Some((frame, at));
                self.live.rtt_ms = rtt_ms;
            }
            NetEvent::PingSample(sample) => {
                self.live.ping_history.push_back(sample);
                if self.live.ping_history.len() > 32 {
                    self.live.ping_history.pop_front();
                }
            }
            NetEvent::Event(event) => self.handle_live_event(event),
            NetEvent::KickBan { banned, reason, by } => {
                self.disconnect(kick_message(banned, &reason, by.as_deref()));
            }
            NetEvent::Closed(reason) => self.transport_ended(reason),
        }
    }

    fn handle_live_event(&mut self, event: LiveEvent) {
        self.live.clock.invalidate_view();
        if let Some(reason) = self.removal_reason(0, &event) {
            self.disconnect(reason);
            return;
        }
        if let Some(game) = &mut self.game {
            crate::sim::apply_event(game, 0, &event);
        }
        self.notify_live_event(0, event);
    }

    fn player_name(&self, id: u32) -> String {
        self.game
            .as_ref()
            .and_then(|game| game.players.iter().find(|player| player.id == id))
            .map(|player| player.name.clone())
            .unwrap_or_else(|| format!("Player {id}"))
    }

    fn dispatch_plugin_live_event(&mut self, actor: u32, event: &LiveEvent) {
        if self.plugin_host_game().is_none() {
            return;
        }

        if matches!(
            event,
            LiveEvent::PlayerInput { .. }
                | LiveEvent::DiscProperties { .. }
                | LiveEvent::PlayerChat { .. }
                | LiveEvent::Chat { .. }
        ) {
            self.apply_plugin_actions();
            return;
        }
        let room = self.plugin_room_snapshot();
        let by = panda_player(&room, actor);
        match event {
            LiveEvent::PlayerLeave { id, reason, banned } => {
                let id = if *id >= 0 { *id as u32 } else { actor };
                let player = panda_player(&room, id);
                self.plugins
                    .call_hook("onPlayerLeave", &[player.clone()], &room);
                if let Some(reason) = reason {
                    self.plugins.call_hook(
                        "onPlayerKicked",
                        &[
                            player,
                            serde_json::json!(reason),
                            serde_json::json!(*banned),
                            by,
                        ],
                        &room,
                    );
                }
                self.plugin_team_history.remove(&id);
            }
            LiveEvent::Pause { paused } => {
                let args = [if by.is_null() {
                    serde_json::Value::Null
                } else {
                    by
                }];
                self.plugins.call_hook(
                    if *paused {
                        "onGamePause"
                    } else {
                        "onGameUnpause"
                    },
                    &args,
                    &room,
                );
            }
            LiveEvent::PlayerTeamChange { id, team } => {
                let Some(id) = (if *id >= 0 { Some(*id as u32) } else { None }) else {
                    return;
                };
                let player = panda_player(&room, id);
                let next = panda_team_id(*team);
                let previous = self
                    .plugin_team_history
                    .get(&id)
                    .copied()
                    .or_else(|| {
                        player
                            .get("team")
                            .and_then(serde_json::Value::as_i64)
                            .map(|value| value as i32)
                    })
                    .unwrap_or(0);
                self.plugin_team_history.insert(id, next);
                self.plugins
                    .call_hook("onPlayerTeamChange", &[player.clone(), by.clone()], &room);
                self.plugins.call_hook(
                    "onTeamChange",
                    &[player, serde_json::json!(next), serde_json::json!(previous)],
                    &room,
                );
            }
            LiveEvent::PlayerAdminChange { id, .. } => {
                let changed = panda_player(&room, if *id >= 0 { *id as u32 } else { actor });
                self.plugins
                    .call_hook("onPlayerAdminChange", &[changed, by], &room);
            }
            LiveEvent::StadiumChange { stadium } => {
                self.plugins.call_hook(
                    "onStadiumChange",
                    &[serde_json::json!(stadium.name), by],
                    &room,
                );
            }
            LiveEvent::KickRate { min, rate, max } => {
                self.plugins.call_hook(
                    "onKickRateLimitSet",
                    &[
                        serde_json::json!(min),
                        serde_json::json!(rate),
                        serde_json::json!(max),
                        by,
                    ],
                    &room,
                );
            }
            _ => {}
        }
        self.apply_plugin_actions();
    }

    fn notify_live_event(&mut self, actor: u32, event: LiveEvent) {
        self.dispatch_plugin_live_event(actor, &event);
        match event {
            LiveEvent::Chat {
                message,
                color,
                style,
                ln,
            } => self.announcement(message, color, style, ln),
            LiveEvent::PlayerChat { message } => {
                let name = self.player_name(actor);
                self.player_chat(&name, &message);
            }
            LiveEvent::PlayerJoin { name, .. } => {
                self.play_sfx(crate::content::sfx::Sfx::Join);
                self.push_notice(format!(
                    "{} joined.",
                    name.unwrap_or_else(|| "One player".into())
                ));
            }
            LiveEvent::PlayerLeave { id, reason, banned } => {
                self.play_sfx(crate::content::sfx::Sfx::Leave);
                let id = if id >= 0 { id as u32 } else { actor };
                let name = self.player_name(id);
                let message = match reason {

                    None => format!("{name} has left"),
                    Some(reason) => {
                        let mut message =
                            format!("{name} was {}", if banned { "banned" } else { "kicked" });
                        if !reason.is_empty() {
                            message.push_str(&format!(" ({reason})"));
                        }
                        message
                    }
                };
                self.push_notice(message);
            }
            LiveEvent::GameStart => {
                self.match_started = true;
                if matches!(self.dialog, Dialog::PlayerMenu | Dialog::KickPlayer) {
                    self.dialog = Dialog::None;
                    self.focus = Focus::None;
                }
                self.push_notice("Game started");
            }
            LiveEvent::GameStop => {
                self.match_started = false;
                self.push_notice("Game stopped");
            }
            LiveEvent::Pause { paused } => {
                self.push_notice(if paused {
                    "Game paused"
                } else {
                    "Game resumed"
                });
            }
            LiveEvent::Limit { kind, value } => {
                let label = match kind {
                    0 => "Score limit",
                    1 => "Time limit",
                    _ => "Limit",
                };
                self.push_notice(format!("{label} set to {value}."));
            }
            LiveEvent::StadiumChange { stadium } => {
                if stadium.builtin_id.is_none() {
                    let hash = hb_proto::replay::stadium_checksum(&stadium);
                    let by = self
                        .game
                        .as_ref()
                        .and_then(|g| g.player(actor))
                        .map(|p| format!(" by {}", p.name))
                        .unwrap_or_default();
                    self.push_notice(format!(
                        "Stadium \"{}\" ({hash:08X}) loaded{by}",
                        stadium.name
                    ));
                }
            }
            LiveEvent::PlayerTeamChange { id, team } => {
                let id = if id >= 0 { id as u32 } else { actor };
                let label = match team {
                    Team::Red => "Red",
                    Team::Blue => "Blue",
                    Team::Spectator => "Spectators",
                };
                self.push_notice(format!("{} was moved to {label}.", self.player_name(id)));
            }
            LiveEvent::TeamsLock { .. } => {}
            LiveEvent::PlayerAdminChange { id, admin } => {
                let id = if id >= 0 { id as u32 } else { actor };
                let name = self.player_name(id);
                self.push_notice(if admin {
                    format!("{name} was given admin rights")
                } else {
                    format!("{name}'s admin rights were taken away")
                });
            }
            LiveEvent::AutoTeam => {}
            LiveEvent::PlayerCountry { .. } => {
                self.push_notice(format!("{} changed their avatar.", self.player_name(actor)));
            }
            LiveEvent::TeamColors { .. } => {}
            LiveEvent::KickRate { min, rate, max } => {
                self.push_notice(format!(
                    "Kick Rate Limit set to (min: {min}, rate: {rate}, burst: {max})."
                ));
            }

            LiveEvent::Avatar { .. }
            | LiveEvent::Raw { .. }
            | LiveEvent::PlayerInput { .. }
            | LiveEvent::PlayerAvatar { .. }
            | LiveEvent::PingList { .. }
            | LiveEvent::PlayerOrder { .. }
            | LiveEvent::PlayerAvatarUrl { .. }
            | LiveEvent::DiscProperties { .. } => {}
        }
    }

    fn save_observations(&mut self, publish: bool) {
        use crate::content::local_storage as storage;
        let uid = settings_store::uid();
        let s = &self.stats;
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        storage::edit(|edit| {
            for (key, value) in [
                (
                    "pandaStatsCache",
                    serde_json::json!({"n":uid,"g":s.g,"a":s.a,"og":s.og,"w":s.w,"l":s.l,"d":s.d,"m":s.m,"t":time}),
                ),
                (
                    "pandaIndCache",
                    serde_json::json!({"tc":s.tc,"sh":s.sh,"ps":s.ps,"cl":s.cl,"bm":s.bm,"bn":s.bn,"t":time}),
                ),
            ] {
                let mut all = edit
                    .get(key)
                    .and_then(|raw| {
                        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(raw).ok()
                    })
                    .unwrap_or_default();
                all.insert(uid.clone(), value);
                edit.set(key, serde_json::Value::Object(all).to_string());
            }
        });
        if publish {
            self.publish_profile_field(None);
        }
    }

    fn sample_ball_motion(&mut self) {
        if !self.online || self.replay.is_some() {
            return;
        }
        let Some(id) = self.local else {
            return;
        };
        let Some(game) = self.game.as_ref().filter(|g| g.is_running()) else {
            return;
        };
        if let Some(ball) = game.discs.get(game.ball) {
            if self.observations.sample(
                &mut self.stats,
                self.loader_start.elapsed().as_secs_f64() * 1000.,
                id,
                ball.pos,
            ) {
                self.save_observations(false);
            }
        }
    }

    /// Native colour dialog when the system has one, otherwise the preset menu.
    fn choose_ball_color(&mut self) {
        use crate::content::ball_style;
        if ball_style::native_picker_available() {
            if !ball_style::request_pick() {
                self.toast("Ya hay un selector de color abierto");
            }
            return;
        }
        let selected = ball_style::PRESETS
            .iter()
            .position(|(_, hex)| *hex == ball_style::color_hex())
            .unwrap_or(0);
        self.select = Some(SelectState {
            options: ball_style::PRESETS
                .iter()
                .map(|(name, _)| (*name).to_string())
                .collect(),
            actions: (0..ball_style::PRESETS.len())
                .map(Action::BallColorPreset)
                .collect(),
            selected,
            scroll: 0,
            rect: macroquad::prelude::Rect::new(self.mouse.0, self.mouse.1, 240., 30.),
        });
    }

    fn poll_ball_color(&mut self) {
        use crate::content::ball_style::{self, BallMode, PickOutcome};
        if let Some(PickOutcome::Picked(hex)) = ball_style::poll_pick() {
            ball_style::set_color(hex);
            BallMode::Color.save();
            self.toast("Color de la pelota actualizado");
        }
    }

    fn exit_to_directory(&mut self) {
        self.cancel_captcha();
        self.leave_online();
        self.screen = Screen::Rooms;
        self.dialog = Dialog::None;
        self.focus = Focus::None;
    }
    fn leave_online(&mut self) {
        self.release_room(false);
    }

    fn release_room(&mut self, keep_recording: bool) {

        if let Some(host) = &mut self.host {
            host.room_id.clear();
        }
        self.plugins.leave_room();
        if self.plugins.visible {
            self.plugins.visible = false;
            self.select = None;
            self.focus = Focus::None;
            self.hits.clear();
        }
        self.plugin_prev_players.clear();
        self.plugin_prev_match = false;
        self.plugin_prev_ball_control.clear();
        self.plugin_team_history.clear();
        self.flush_host_activity();
        self.finished_replay = self
            .recorder
            .take()
            .filter(|_| keep_recording)
            .map(|r| r.finish(self.recorder_frame()));
        self.room.recording = false;
        self.observations = Default::default();
        if let Some(host) = self.host.take() {
            let _ = host.link.commands.send(HostCommand::Close);
        }
        if let Some(commands) = self.live.commands.take() {
            let _ = commands.send(NetCommand::Close);
        }
        self.live = Default::default();
        self.game = None;
        self.local = None;
        self.match_started = false;
        self.match_view = Default::default();
        crate::content::image_data::release_match_textures();
        self.room_panel.take();
        self.chat.clear();
        self.chat_editor = Default::default();
        self.roster_drag = None;
        self.scroll_capture = None;
        self.room_player = None;
        self.replay = None;
        self.video_export = None;
        self.replay_export = Default::default();
        self.input = Input::default();
        self.practice_stadium = None;
        self.stadium_index = 0;
        self.stadium_selected = Some(0);
        self.stadium_target = 0.;
        self.stadium_scroll = 0.;
        self.room = Default::default();
        self.room_link.clear();
        self.hits.clear();
        self.select = None;
        self.chat_drag = None;
        self.camera_chat = None;
        self.online = false;
        self.last_input_bits = 0;
    }

    fn commit_fake_ping(&mut self) {
        let parsed = parse_fake_ping(&self.fake_ping_input, 999_999);
        self.fake_ping = parsed;
        match parsed {
            Some(value) => crate::content::local_storage::set("pandaFakePing", value.to_string()),
            None => crate::content::local_storage::remove("pandaFakePing"),
        }
    }

    pub fn auth_paste(&mut self, text: &str) {
        let text = text.trim().trim_matches(|c| c == '"' || c == '\'');
        self.auth_key_input = text
            .chars()
            .filter(|ch| !ch.is_control())
            .take(1024)
            .collect();
    }

    fn load_stadium(&mut self) {
        let Some(path) = crate::platform::pick_stadium_file() else {
            return;
        };
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                self.toast(format!("Error loading stadium file: {error}"));
                return;
            }
        };
        self.open_stadium_source(&source);
    }

    fn open_stadium_source(&mut self, source: &str) {
        match Stadium::from_json5(source) {
            Ok(stadium) => self.import_stadium(stadium),
            Err(e) => self.toast(format!("Error loading stadium file: {e}")),
        }
    }

    fn import_stadium(&mut self, stadium: Stadium) {
        if self.game.is_some() {
            self.room_event(LiveEvent::StadiumChange { stadium }, 0, false);
        } else {
            self.practice_stadium = Some(stadium);
        }
        self.stadium_selected = None;
        self.dialog = Dialog::None;
    }

    fn export_stadium(&mut self) {
        let Some(index) = self.stadium_selected else {
            return;
        };
        let Some(choice) = self.stadiums.get(index) else {
            return;
        };
        let source = match choice.export() {
            Ok(s) => s,
            Err(e) => {
                self.toast(e);
                return;
            }
        };
        let name = sanitize_file_name(&choice.name);
        let Some(path) = crate::platform::save_file("Export stadium", &format!("{name}.hbs"))
        else {
            return;
        };
        match std::fs::write(&path, source.as_bytes()) {
            Ok(()) => self.toast(format!("Stadium exported to {}", path.display())),
            Err(error) => self.toast(format!("Could not export stadium: {error}")),
        }
    }

    fn save_disconnected_replay(&mut self) {
        let Some(replay) = self.finished_replay.as_mut() else {
            self.toast("No hay repetición disponible");
            return;
        };
        match save_replay(replay) {
            Ok(path) => {
                self.finished_replay = None;
                self.toast(format!("Repetición guardada en {}", path.display()));
            }
            Err(error) => self.toast(format!("Could not save replay: {error}")),
        }
    }

    pub fn apply(&mut self, action: Action) {
        if matches!(
            action,
            Action::ToggleFilter(_)
                | Action::ToggleFavorite(_)
                | Action::ToggleFavoritesOnly
                | Action::ConfirmLocation
                | Action::ClearLocationOverride
        ) {
            self.rooms.projection.take();
        }

        let persist = matches!(
            action,
            Action::ToggleSound
                | Action::SetVolume(_)
                | Action::ToggleFps
                | Action::ToggleHeader
                | Action::ToggleFavorite(_)
                | Action::ToggleFavoritesOnly
                | Action::ConfirmLocation
                | Action::ClearLocationOverride
                | Action::RemoveBinding(_, _)
                | Action::ToggleSetting(_)
                | Action::SetSettingIndex(_, _)
        ) || (matches!(action, Action::Goto(Screen::Rooms))
            && self.screen == Screen::Home
            && layout::valid_nickname(&self.nickname));
        self.apply_action(action);
        if self.focus != Focus::Chat {
            self.chat_editor.dismiss();
        }
        if persist {
            self.save_settings();
        }
    }

    fn apply_action(&mut self, action: Action) {
        match action {
            Action::MusicGrip { frame, resize } => {
                self.music_gesture = Some(music_window::Gesture::new_scaled(
                    frame,
                    self.mouse,
                    resize,
                    self.music_external_scale,
                ));
            }
            Action::Noop
            | Action::WheelRows(..)
            | Action::RoomDrop(_)
            | Action::RoomLimitMenu { .. } => {}
            Action::RoomRow(id) => {
                if self.room.admin && self.replay.is_none() {
                    self.roster_drag = Some((id, self.mouse));
                } else {
                    self.apply(Action::RoomPlayerMenu(id));
                }
            }
            Action::Goto(screen) => {
                if self.screen == Screen::Home
                    && screen == Screen::Rooms
                    && !layout::valid_nickname(&self.nickname)
                {
                    self.focus = Focus::Nickname;
                    return;
                }

                if screen == Screen::Rooms
                    && matches!(
                        self.screen,
                        Screen::Connecting
                            | Screen::RoomPassword
                            | Screen::Disconnected
                            | Screen::Game
                            | Screen::Room
                    )
                {
                    self.exit_to_directory();
                }
                self.screen = screen;
                self.dialog = Dialog::None;
                self.focus = if screen == Screen::Home {
                    Focus::Nickname
                } else {
                    Focus::None
                };
                self.settings.press_key = None;
                if screen == Screen::Rooms
                    && matches!(self.rooms.status, RoomsStatus::Idle | RoomsStatus::Error(_))
                {
                    self.refresh_rooms();
                }
                if screen == Screen::CreateRoom {
                    self.create = CreateRoomState::new(&self.nickname);
                    self.focus = Focus::CreateName;
                }
            }
            Action::RefreshRooms => self.refresh_rooms(),
            Action::ToggleHeader => {
                if matches!(self.screen, Screen::Room | Screen::Game) {
                    return;
                }
                self.header_hidden = !self.header_hidden;
                if self.header_hidden && self.focus == Focus::HeaderLink {
                    self.focus = Focus::None;
                }
            }
            Action::HeaderGo => {
                let link = self.header_link.trim().to_string();
                let parsed = link
                    .strip_prefix("https://www.haxball.com/play?c=")
                    .and_then(|rest| {
                        let bytes = rest.as_bytes();
                        if bytes.len() < 11 || !bytes[..11].iter().all(|b| b.is_ascii()) {
                            return None;
                        }
                        let tail = &bytes[11..];
                        if tail.is_empty() {
                            Some((rest[..11].to_string(), false))
                        } else if tail == b"&p=1" {
                            Some((rest[..11].to_string(), true))
                        } else {
                            None
                        }
                    });
                self.header_link.clear();
                match parsed {
                    Some((code, protected)) => {
                        self.header_enter_until = Some(self.clock + 1.0);
                        if protected {
                            self.room_password.clear();
                            self.pending_join_code = Some(code);
                            self.screen = Screen::RoomPassword;
                            self.focus = Focus::RoomPassword;
                        } else {
                            self.live.status = JoinStatus::Idle;
                            self.start_join_id(code, "");
                            self.screen = Screen::Connecting;
                            self.connecting_log.clear();
                            self.connecting_log.push("Conectando...".into());
                        }
                    }
                    None => {
                        self.header_link_error = Some(self.clock + 1.3);
                    }
                }
            }
            Action::SelectRoom(index) => {
                self.rooms.selected = Some(index);
            }
            Action::JoinSelectedRoom => {
                let Some(index) = self.selected_room() else {
                    return;
                };
                let password = self
                    .rooms
                    .rooms
                    .get(index)
                    .map(|room| room.password_protected)
                    .unwrap_or(false);
                self.live.status = JoinStatus::Idle;
                if password {
                    self.room_password.clear();
                    self.pending_join_code =
                        self.rooms.rooms.get(index).map(|room| room.id.clone());
                    self.screen = Screen::RoomPassword;
                    self.focus = Focus::RoomPassword;
                } else {
                    self.start_join(index);
                    self.screen = Screen::Connecting;
                    self.connecting_log.clear();
                    self.connecting_log.push("Conectando...".into());
                }
            }
            Action::ConfirmJoin => {
                let token = self.token.trim().to_string();
                if self.pending_host.is_some() {
                    self.dialog = Dialog::None;
                    if token.starts_with("thr") {
                        crate::content::local_storage::set("pandaHeadlessToken", &token);
                        self.headless_token = Some(token.clone());
                        self.start_host_with_headless(&token);
                    } else {
                        self.start_host(&token);
                    }
                    return;
                }
                if let Some(code) = self.pending_join_code.take() {
                    self.dialog = Dialog::None;
                    self.start_join_id(code, &token);
                    self.screen = Screen::Connecting;
                    self.connecting_log.clear();
                    self.connecting_log.push("Conectando...".into());
                } else if let Some(index) = self.rooms.selected {
                    self.dialog = Dialog::None;
                    self.start_join(index);
                    self.screen = Screen::Connecting;
                    self.connecting_log.clear();
                    self.connecting_log.push("Conectando...".into());
                }
            }
            Action::OpenDialog(dialog) => {
                self.dialog = dialog;
                self.focus = Focus::None;
                match dialog {
                    Dialog::JoinInfo => self.focus = Focus::Token,
                    Dialog::Settings => {
                        self.reset_settings_scroll();
                        if self.settings.tab == settings_view::SETTINGS_TAB_PROFILE {
                            self.profiles.request();
                        }
                    }
                    Dialog::KickPlayer => self.focus = Focus::KickReason,
                    Dialog::PickStadium => {
                        self.stadium_selected = Some(self.stadium_index);
                        self.stadium_target = 0.;
                        self.stadium_scroll = 0.0;
                    }
                    Dialog::ChangeLocation => {
                        self.location_selected = countries::index_of(&self.country).or(Some(0));
                        self.location_target = 0.;
                        self.location_scroll = 0.0;
                    }
                    Dialog::RoomLink => self.room_link = self.room.link.clone(),
                    Dialog::PlayerMenu => {
                        if self.room_player.is_none() {
                            self.room_player = self.local.or_else(|| {
                                self.game
                                    .as_ref()
                                    .and_then(|game| game.players.first().map(|p| p.id))
                            });
                        }
                    }
                    _ => {}
                }
            }
            Action::RetryCaptcha => {
                self.captcha_token_cache = None;
                self.captcha_error = None;
                if let Some(code) = self.pending_join_code.clone() {
                    self.start_join_id(code, "");
                } else if self.pending_host.is_some() {
                    self.start_host("");
                } else {
                    self.toast("No hay una verificación pendiente");
                }
            }
            Action::CloseDialog => {
                self.profile_panel = ProfilePanel::Closed;
                if self.captcha_active || self.pending_join_code.is_some() || self.pending_host.is_some() {
                    self.cancel_captcha();
                }
                self.dialog = Dialog::None;
                self.focus = Focus::None;
                self.settings.press_key = None;
                self.select = None;
                self.auth_editor = None;
                self.auth_key_input.clear();
            }
            Action::LeaveGame => self.exit_to_directory(),
            Action::ResetPositions => {

                if !self.online && self.replay.is_none() {
                    if let Some(game) = &mut self.game {
                        game.reset_positions();
                    }
                    self.push_notice("Positions reset.");
                }
            }
            Action::ToggleSound => {
                self.sound_on = !self.sound_on;
                self.toast(if self.sound_on {
                    "Sonido activado"
                } else {
                    "Sonido desactivado"
                });
            }
            Action::SetVolume(volume) => {

                self.volume = self
                    .volume_bar
                    .filter(|bar| bar.h > 0.0)
                    .map(|bar| (1.0 - (self.mouse.1 - bar.y) / bar.h).clamp(0.0, 1.0))
                    .unwrap_or(volume)
                    .clamp(0.0, 1.0);
                self.sound_on = true;
                self.volume_drag = true;
            }
            Action::ReadRoomNotice => {
                if let Some(notice) = &self.notice {
                    self.simple = SimpleDialogState {
                        title: "Aviso de salas".into(),
                        content: screens::strip_html(notice),
                        buttons: vec!["Cerrar".into()],
                        affirmative: None,
                        primary: None,
                    };
                    self.dialog = Dialog::Simple;
                }
            }
            Action::CloseNotice => {
                if let Some(notice) = self.notice.take() {
                    self.notice_dismissed = Some(notice);
                }
            }
            Action::ChatLog => {
                self.focus = Focus::None;
                self.chat.start_selection();
            }
            Action::ScrollThumb(_) | Action::MusicRange { .. } => {}
            Action::ChatScrollBar(top) => self.chat.start_drag(self.mouse.1, top),
            Action::ChatResize => {
                self.chat_drag = Some((self.mouse.1, self.match_chat_height()));
            }
            Action::ToggleFps => self.show_fps = !self.show_fps,
            Action::TogglePlayers => self.apply(Action::ToggleRoomMenu),
            Action::Focus(focus) => self.focus = focus,
            Action::ChatCaret(pos) => {
                self.focus = Focus::Chat;
                self.chat_editor.begin_drag(pos);
            }
            Action::CompleteChat(row) => {
                if self.focus == Focus::Chat {
                    self.chat_editor.accept(row);
                }
            }
            Action::SendChat => {
                let message = self.chat_editor.take();
                self.focus = Focus::None;
                self.send_chat_message(message);
            }
            Action::ToggleFilter(filter) => match filter {
                RoomFilter::Locked => self.filter_locked = !self.filter_locked,
                RoomFilter::Full => self.filter_full = !self.filter_full,
                RoomFilter::Empty => self.filter_empty = !self.filter_empty,
            },
            Action::RoomScrollTo(fraction) => {
                let max = self.room_scroll_max();
                self.rooms.scroll_target = (fraction.clamp(0.0, 1.0) * max).clamp(0.0, max);
                self.room_scroll_drag = true;
            }
            Action::ToggleFavorite(name) => {
                let name = name.trim_matches(js::whitespace);
                if self.is_favorite(name) {
                    self.favorite_rooms.retain(|f| f != name);
                } else if !name.is_empty() {
                    self.favorite_rooms.push(name.to_string());
                }
            }
            Action::ToggleFavoritesOnly => self.favorites_only = !self.favorites_only,
            Action::ColorAngle(_) => {}
            Action::ColorMode(target, i) => {
                target.color_mut(self).t = [target.off(), "solid", "grad"][i.min(2)].into();
                self.commit_color(target);
            }
            Action::PickColor(target, second) => {
                let current = target.color_mut(self);
                let col = if second {
                    &mut current.b
                } else {
                    &mut current.a
                };
                if let Some(hex) = crate::platform::pick_color(col) {
                    *col = hex;
                    self.commit_color(target);
                }
            }
            Action::ProfilePanel(panel) => {
                self.profile_detail = None;
                if let ProfilePanel::Player(i) = panel {
                    let Some(p) = self
                        .profile_snapshot
                        .ranking
                        .get(i)
                        .filter(|p| p.uid != profile_uid())
                    else {
                        return;
                    };
                    self.profiles.open_player(p);
                    self.profile_detail = Some(p.clone());
                }
                self.profile_panel = panel;
                self.focus = Focus::None;
                self.select = None;
                if panel == ProfilePanel::More {
                    self.rank_scroll = 0.;
                    self.rank_target = 0.;
                    self.profile_search.clear();
                }
            }
            Action::ConfirmOwnDelete => {
                if self.dialog == Dialog::Settings
                    && self.settings.tab == settings_view::SETTINGS_TAB_PROFILE
                    && self.profile_panel == ProfilePanel::Delete
                {
                    self.profile_panel = ProfilePanel::Closed;
                    self.profiles.delete_own();
                    self.toast("Eliminando tu perfil…");
                }
            }
            Action::ResetOwnStats => {
                self.stats = Default::default();
                self.observations = Default::default();
                self.save_observations(true);
                let uid = profile_uid();
                for p in self
                    .profile_snapshot
                    .ranking
                    .iter_mut()
                    .chain(self.profile_snapshot.own.iter_mut())
                    .filter(|p| p.uid == uid)
                {
                    p.stats = Some(self.stats.clone());
                }
                self.profile_snapshot.ranking.sort_by_key(|p| {
                    std::cmp::Reverse(crate::content::profiles_client::rank_key(p.stats.as_ref()))
                });
                self.toast("Stats reiniciadas.");
            }
            Action::ProfileImage { banner, clear } => self.edit_profile_image(banner, clear),
            Action::ProfileSearch => {
                self.rank_scroll = 0.;
                self.rank_target = 0.;
            }
            Action::SettingsTab(tab) => {
                self.profile_panel = ProfilePanel::Closed;
                self.settings.tab = tab.min(8);
                if self.settings.tab != settings_view::SETTINGS_TAB_AUTH {
                    self.auth_editor = None;
                    self.auth_key_input.clear();
                    if matches!(self.focus, Focus::AuthName | Focus::AuthKey) {
                        self.focus = Focus::None;
                    }
                }
                self.reset_settings_scroll();
                self.select = None;
                if self.settings.tab == settings_view::SETTINGS_TAB_PROFILE {
                    self.profiles.request();
                }
            }
            Action::ClearFakePing => {
                self.fake_ping = None;
                self.fake_ping_input.clear();
                crate::content::local_storage::remove("pandaFakePing");
            }
            Action::CopyAuthProfile(id) => {
                match self
                    .auth_profiles
                    .list
                    .iter()
                    .find(|profile| profile.id == id)
                {
                    Some(profile) => {
                        crate::platform::clipboard_set(&profile.key);
                        self.toast("Private key copiada al portapapeles.");
                    }
                    None => self.toast("Ese perfil ya no existe."),
                }
            }
            Action::NewAuthProfile => {
                if self.auth_editor.is_some() {
                    return;
                }
                if self.auth_profiles.list.len() >= crate::content::auth::MAX_PROFILES {
                    self.toast("Máximo 4 perfiles de auth.");
                } else {
                    self.auth_editor = Some(AuthEditorState {
                        id: None,
                        name: self.nickname.clone(),
                    });
                    self.auth_key_input.clear();
                    self.focus = Focus::AuthName;
                    self.reset_settings_scroll();
                }
            }
            Action::EditAuthProfile(id) => {
                if let Some(profile) = self
                    .auth_profiles
                    .list
                    .iter()
                    .find(|profile| profile.id == id)
                {
                    self.auth_key_input = profile.key.clone();
                    self.auth_editor = Some(AuthEditorState {
                        id: Some(id),
                        name: profile.name.clone(),
                    });
                    self.focus = Focus::AuthKey;
                    self.reset_settings_scroll();
                }
            }
            Action::SaveAuthProfile => self.save_auth_profile(),
            Action::GenerateEditorAuth => {
                let key = crate::content::auth::fresh();
                self.auth_key_input = key.as_str().to_string();
                self.focus = Focus::AuthKey;
                self.toast("Nueva auth generada.");
            }
            Action::CancelAuthProfile => {
                self.auth_editor = None;
                self.auth_key_input.clear();
                self.focus = Focus::None;
            }
            Action::ActivateAuthProfile(id) => self.activate_auth_profile(&id),
            Action::DeleteAuthProfile(id) => {
                if self.auth_profiles.list.len() <= 1 {
                    self.toast("Tiene que quedar al menos un perfil.");
                } else {
                    self.simple = SimpleDialogState {
                        title: "Borrar perfil".into(),
                        content: "Se va a borrar este perfil y su auth. Esta acción no se puede deshacer."
                            .into(),
                        buttons: vec!["Cancelar".into(), "Borrar".into()],
                        affirmative: Some(Action::ConfirmDeleteAuthProfile(id)),
                        primary: None,
                    };
                    self.dialog = Dialog::Simple;
                }
            }
            Action::ConfirmDeleteAuthProfile(id) => {
                self.dialog = Dialog::None;
                self.delete_auth_profile(&id);
            }
            Action::BrowserAuthProfile(id) => {
                match crate::content::legacy_storage::import_auth_from_browsers() {
                    Some(found) => match crate::content::auth::validate(&found.key) {
                        Ok(key) => {
                            let public = key.public_id().to_string();
                            if self
                                .auth_profiles
                                .list
                                .iter()
                                .any(|profile| profile.id != id && profile.id == public)
                            {
                                self.toast("Esa auth ya está en otro perfil.");
                                return;
                            }
                            let active = self.auth_profiles.active == id;
                            let mut imported = false;
                            if active {
                                let mut pending = Vec::new();
                                for (name, value) in found.settings {
                                    if crate::content::local_storage::is_obsolete_key(&name) {
                                        continue;
                                    }
                                    if crate::content::local_storage::get(&name).is_none() {
                                        pending.push((name, value));
                                    }
                                }
                                if !pending.is_empty() {
                                    crate::content::local_storage::edit(|edit| {
                                        for (name, value) in pending {
                                            if edit.get(&name).is_none() {
                                                edit.set(&name, value);
                                                imported = true;
                                            }
                                        }
                                    });
                                }
                            }
                            if imported {
                                let tab = self.settings.tab;
                                let refreshed = settings_store::load();
                                self.settings = refreshed.settings;
                                self.settings.tab = tab;
                                self.favorite_rooms = refreshed.favorite_rooms;
                                self.favorites_only = refreshed.favorites_only;
                                self.country = refreshed.country;
                                self.sound_on = refreshed.sound_on;
                                self.show_fps = refreshed.show_fps;
                                self.volume = refreshed.volume;
                                self.header_hidden = refreshed.header_hidden;
                                if !refreshed.nickname.is_empty() {
                                    self.nickname = refreshed.nickname;
                                }
                                self.fake_ping =
                                    crate::content::local_storage::get("pandaFakePing")
                                        .and_then(|value| parse_fake_ping(&value, 99_999_999));
                                self.fake_ping_input = self
                                    .fake_ping
                                    .map(|value| value.to_string())
                                    .unwrap_or_default();
                                self.live.extrapolation =
                                    crate::content::local_storage::get("extrapolation")
                                        .and_then(|value| value.parse::<i32>().ok())
                                        .unwrap_or(0)
                                        .clamp(-200, 1000) as f64
                                        * 0.06;
                            }
                            if let Some(profile) =
                                self.auth_profiles.list.iter_mut().find(|p| p.id == id)
                            {
                                profile.id = public.clone();
                                profile.key = key.as_str().to_string();
                            }
                            if active {
                                self.auth_profiles.active = public;
                                let _ = crate::content::auth::save(key.as_str());
                                self.auth_key = Some(key);
                                self.auth_key_error = false;
                                self.save_settings();
                            }
                            crate::content::auth::save_profiles(&self.auth_profiles);
                            self.toast(if imported {
                                format!(
                                    "Auth importada desde {}. Reabrí la app para aplicar el resto de los datos.",
                                    found.source
                                )
                            } else {
                                format!("Auth importada desde {}.", found.source)
                            });
                        }
                        Err(error) => self.toast(format!("Clave privada no válida: {error}")),
                    },
                    None => self.toast(
                        "No se encontró HaxBall en los navegadores. Si están abiertos, cerralos y reintentá.",
                    ),
                }
            }
            Action::GenerateAuthProfile(id) => {
                self.simple = SimpleDialogState {
                    title: "Generar auth".into(),
                    content:
                        "Generar una auth nueva reemplaza la de este perfil. Los servidores lo verán como otro jugador."
                            .into(),
                    buttons: vec!["Cancelar".into(), "Generar nueva".into()],
                    affirmative: Some(Action::ConfirmGenerateAuthProfile(id)),
                    primary: None,
                };
                self.dialog = Dialog::Simple;
            }
            Action::ConfirmGenerateAuthProfile(id) => {
                self.dialog = Dialog::None;
                let key = crate::content::auth::fresh();
                let public = key.public_id().to_string();
                let active = self.auth_profiles.active == id;
                if let Some(profile) = self.auth_profiles.list.iter_mut().find(|p| p.id == id) {
                    profile.id = public.clone();
                    profile.key = key.as_str().to_string();
                }
                if active {
                    self.auth_profiles.active = public;
                    let _ = crate::content::auth::save(key.as_str());
                    self.auth_key = Some(key);
                    self.auth_key_error = false;
                }
                crate::content::auth::save_profiles(&self.auth_profiles);
                self.toast("Nueva auth generada.");
            }
            Action::ThemeSub(sub) => {
                self.settings.theme_sub = sub.min(2);
                self.reset_settings_scroll();
            }
            Action::SelectTheme(id) => {
                let _ = theme::select(&id);
            }
            Action::NewTheme => {

                self.reset_settings_scroll();
                let _ = theme_editor::open_new();
                self.settings.theme_sub = 1;
                self.focus = Focus::None;
            }
            Action::ThemeEditor(action) => {
                if matches!(action, ThemeEditorAction::Edit(_)) {
                    self.settings.theme_sub = 1;
                    self.reset_settings_scroll();
                    self.focus = Focus::None;
                }
                let focus = match &action {
                    ThemeEditorAction::FocusName => Some(Focus::ThemeEditorName),
                    ThemeEditorAction::EditVar(_) => Some(Focus::ThemeEditorValue),
                    ThemeEditorAction::Done
                    | ThemeEditorAction::Delete
                    | ThemeEditorAction::DeleteRow(_) => Some(Focus::None),
                    _ => None,
                };
                theme_editor::apply(action, self.mouse);
                if let Some(focus) = focus {
                    self.focus = focus;
                }
            }
            Action::SelectWallpaper(index) => wallpaper::set_active(Some(index)),
            Action::SelectFieldBg(index) => {
                crate::content::field_bg::select(if index == 0 { None } else { Some(index - 1) })
            }
            Action::PickAvatar => {
                self.pick_and_set_image(ImageKind::Avatar, "No se pudo leer la imagen del avatar");
            }
            Action::ClearAvatar => {
                crate::content::local_storage::remove("pandaAvatar");
                self.toast("Avatar quitado");
            }
            Action::PickBallTexture => {
                self.pick_and_set_image(ImageKind::Ball, "No se pudo leer la imagen de la pelota")
            }
            Action::ClearBallTexture => {
                use crate::content::ball_style::BallMode;
                crate::content::local_storage::remove("pandaBallTexture");
                crate::content::local_storage::remove("pandaBallZoom");
                crate::content::local_storage::remove("pandaBallOx");
                crate::content::local_storage::remove("pandaBallOy");
                crate::content::local_storage::remove("pandaUseBallImage");
                BallMode::Normal.save();
                self.toast("Imagen de pelota quitada");
            }
            Action::BallMode(index) => {
                use crate::content::ball_style::BallMode;
                let mode = BallMode::OPTIONS[index.min(BallMode::OPTIONS.len() - 1)];
                mode.save();
                if mode == BallMode::Image
                    && crate::content::local_storage::get("pandaBallTexture").is_none()
                {
                    self.pick_and_set_image(
                        ImageKind::Ball,
                        "No se pudo leer la imagen de la pelota",
                    );
                } else if mode == BallMode::Color
                    && crate::content::local_storage::get("pandaBallColor").is_none()
                {
                    // First time in colour mode: ask for the colour right away.
                    self.choose_ball_color();
                }
            }
            Action::PickBallColor => self.choose_ball_color(),
            Action::BallColorPreset(index) => {
                crate::content::ball_style::set_preset(index);
                self.toast("Color de la pelota actualizado");
            }
            Action::OpenImageEditor(kind) => self.open_image_editor(kind),
            Action::ImageEditorPanStart => {
                if let Some(editor) = &mut self.image_editor {
                    editor.drag = Some(ImageEditorDrag::Pan { last: self.mouse });
                }
            }
            Action::ImageEditorZoomStart => {
                if let Some(editor) = &mut self.image_editor {
                    editor.drag = Some(ImageEditorDrag::Zoom);
                    if let Some(slider) = self.image_editor_slider {
                        editor.fit.zoom = image_editor_view::zoom_from_mouse(self.mouse, slider);
                    }
                }
            }
            Action::ImageEditorNoop => {}
            Action::ImageEditorReset => {
                if let Some(editor) = &mut self.image_editor {
                    editor.fit = ImageFit::reset();
                    editor.drag = None;
                }
            }
            Action::ImageEditorCommit => self.commit_image_editor(),
            Action::PickFieldBg => {
                if let Some(path) = crate::platform::pick_image() {
                    match crate::content::image_data::read_data_uri(&path) {
                        Some(uri) => {
                            crate::content::field_bg::set(Some(uri));
                            self.toast("Fondo de cancha actualizado");
                        }
                        None => self.toast("No se pudo leer la imagen del fondo"),
                    }
                }
            }
            Action::OpenReplayFile => {
                if let Some(path) = crate::platform::pick_file("Abrir repetición") {
                    self.open_replay_file(&path);
                }
            }
            Action::ToggleWallpaper => {
                let next = match wallpaper::active() {
                    Some(_) => None,
                    None => Some(0),
                };
                wallpaper::set_active(next);
            }
            Action::ChangeNick => {
                self.screen = Screen::Home;
                self.dialog = Dialog::None;
                self.focus = Focus::Nickname;
            }
            Action::CreateRoom => {
                self.create = CreateRoomState::new(&self.nickname);
                self.screen = Screen::CreateRoom;
                self.dialog = Dialog::None;
                self.focus = Focus::CreateName;
            }
            Action::ConfirmCreateRoom => {
                let name = self.create.name.trim().to_string();
                if name.is_empty() {
                    self.toast("El nombre de la sala es obligatorio");
                    return;
                }
                self.cancel_captcha();
                self.pending_host = Some(HostLaunch {
                    name,
                    password: (!self.create.password.trim().is_empty())
                        .then(|| self.create.password.trim().to_string()),
                    max_players: self.create.max_players,
                    unlisted: self.create.unlisted,
                });
                self.token.clear();
                self.start_host("");
            }
            Action::CancelCreateRoom => {
                self.screen = Screen::Rooms;
                self.dialog = Dialog::None;
                self.focus = Focus::None;
            }
            Action::ToggleUnlisted => {
                self.create.unlisted = !self.create.unlisted;
            }
            Action::CreateMaxPlayers(value) => {
                self.create.max_players = value.clamp(2, MAX_ROOM_PLAYERS);
            }
            Action::SelectStadium(index) => {
                self.stadium_selected = Some(index);
            }
            Action::ConfirmStadium => {
                if let Some((index, choice)) = self
                    .stadium_selected
                    .and_then(|i| Some((i, self.stadiums.get(i)?)))
                {
                    if self.game.is_some() {
                        let stadium = match choice.load() {
                            Ok(s) => s,
                            Err(e) => {
                                self.toast(e);
                                return;
                            }
                        };
                        self.room_event(LiveEvent::StadiumChange { stadium }, 0, false);
                    }
                    self.practice_stadium = None;
                    self.stadium_index = index;
                }
                self.dialog = Dialog::None;
            }
            Action::DeleteStadium => {
                if let Some(index) = self.stadium_selected {
                    if self.stadiums.get(index).is_some_and(|s| !s.bundled()) {
                        if let StadiumSource::Stored(id) = self.stadiums[index].source {
                            if let Err(error) = crate::content::stadium_store::delete(id) {
                                self.toast(format!("No se pudo borrar el estadio: {error}"));
                                return;
                            }
                        }
                        self.stadiums.remove(index);
                        self.stadium_index = match self.stadium_index.cmp(&index) {
                            std::cmp::Ordering::Less => self.stadium_index,
                            std::cmp::Ordering::Equal => 0,
                            std::cmp::Ordering::Greater => self.stadium_index - 1,
                        };
                        self.stadium_selected = Some(self.stadium_index);
                        self.toast("Stadium deleted");
                    } else {
                        self.toast("Built-in stadiums cannot be deleted");
                    }
                }
            }
            Action::LoadStadium => self.load_stadium(),
            Action::ExportStadium => self.export_stadium(),
            Action::SelectLocation(index) => {
                self.location_selected = Some(index);
            }
            Action::ConfirmLocation => {
                if let Some(index) = self.location_selected {
                    if let Some((_, code, _, _)) = countries::COUNTRIES.get(index) {
                        self.country = (*code).to_string();
                        self.settings.location_override = Some(index);
                        self.toast(format!("Location: {}", countries::COUNTRIES[index].0));
                    }
                }
                self.dialog = Dialog::None;
            }
            Action::ClearLocationOverride => {
                self.settings.location_override = None;
                if !self.rooms.geo.country.is_empty() {
                    self.country = self.rooms.geo.country.to_ascii_lowercase();
                }
                self.toast("Forced location removed");
            }
            Action::BeginRebind(index) => {
                self.settings.press_key = Some(index.min(INPUT_ACTIONS.len() - 1));
                self.focus = Focus::None;
            }
            Action::RemoveBinding(index, key) => {
                if let Some(keys) = self.settings.bindings.get_mut(index) {
                    keys.retain(|bound| bound != &key);
                }
            }
            Action::CancelRebind => self.settings.press_key = None,
            Action::ToggleSetting(setting) => match setting {
                Setting::SoundMain => self.sound_on = !self.sound_on,
                Setting::SoundChat => self.settings.sound_chat = !self.settings.sound_chat,
                Setting::SoundHighlight => {
                    self.settings.sound_highlight = !self.settings.sound_highlight
                }
                Setting::SoundCrowd => self.settings.sound_crowd = !self.settings.sound_crowd,
                Setting::TeamColors => self.settings.team_colors = !self.settings.team_colors,
                Setting::ShowIndicators => {
                    self.settings.show_indicators = !self.settings.show_indicators
                }
                Setting::ShowAvatars => self.settings.show_avatars = !self.settings.show_avatars,
                Setting::OptLines => self.settings.opt_lines = !self.settings.opt_lines,
                Setting::OptAvatars => self.settings.opt_avatars = !self.settings.opt_avatars,
                Setting::OptDisc => self.settings.opt_disc = !self.settings.opt_disc,
                Setting::OptNames => self.settings.opt_names = !self.settings.opt_names,
                Setting::OptField => self.settings.opt_field = !self.settings.opt_field,
                Setting::OptStraight => self.settings.opt_straight = !self.settings.opt_straight,
                Setting::Glass => self.settings.glass = !self.settings.glass,
                Setting::ChatCompact => self.settings.chat_compact = !self.settings.chat_compact,
                _ => {}
            },
            Action::OpenSelect { .. } => {

            }
            Action::SelectOption(index) => {
                if let Some(select) = self.select.take() {
                    if let Some(action) = select.actions.into_iter().nth(index) {
                        self.apply(action);
                    }
                }
            }
            Action::CloseSelect => self.select = None,
            Action::SetSettingIndex(setting, index) => {
                let clamp = |value: usize, len: usize| value.min(len.saturating_sub(1));
                match setting {
                    Setting::ViewMode => self.settings.viewmode = clamp(index, 9),
                    Setting::FpsLimit => self.settings.fps_limit = clamp(index, FPS_LIMITS.len()),
                    Setting::ResScale => self.settings.res_scale = clamp(index, 4),
                    Setting::Density => self.settings.density = clamp(index, 3),
                    Setting::GameRes => self.settings.game_res = clamp(index, 10),
                    Setting::Font => self.settings.font = clamp(index, 22),
                    Setting::ChatSize => self.settings.chat_size = clamp(index, 4),
                    Setting::ChatOpacity => self.settings.chat_opacity = 20 + clamp(index, 17) * 5,
                    Setting::CameraSmooth => self.settings.camera_smooth = clamp(index, 4),
                    _ => {}
                }
            }
            Action::RoomLeave => self.apply(Action::LeaveGame),
            Action::RoomStart => self.room_event(LiveEvent::GameStart, 0, false),
            Action::RoomStop => self.room_event(LiveEvent::GameStop, 0, false),
            Action::RoomPause => {
                let paused = self.game.as_ref().is_some_and(|g| g.pause_ticks() != 120);
                self.room_event(LiveEvent::Pause { paused }, 0, true);
            }
            Action::RoomAuto => {
                if !self.match_started {
                    self.room_event(LiveEvent::AutoTeam, 0, false);
                }
            }

            Action::RoomRand => {
                if !self.match_started {
                    if let Some(game) = self.game.as_ref() {
                        let mut ids: Vec<_> = game
                            .players
                            .iter()
                            .filter(|p| p.team == Team::Spectator)
                            .map(|p| p.id)
                            .collect();
                        let red = game.players.iter().filter(|p| p.team == Team::Red).count();
                        let blue = game.players.iter().filter(|p| p.team == Team::Blue).count();
                        let teams: &[Team] = match red.cmp(&blue) {
                            std::cmp::Ordering::Equal if ids.len() >= 2 => {
                                &[Team::Red, Team::Blue]
                            }
                            std::cmp::Ordering::Less if !ids.is_empty() => &[Team::Red],
                            std::cmp::Ordering::Greater if !ids.is_empty() => &[Team::Blue],
                            _ => &[],
                        };
                        for team in teams {
                            let i = macroquad::rand::gen_range(0, ids.len());
                            let id = ids.swap_remove(i);
                            self.room_event(
                                LiveEvent::PlayerTeamChange {
                                    id: id as i32,
                                    team: *team,
                                },
                                0,
                                false,
                            );
                        }
                    }
                }
            }
            Action::RoomLock => {
                if !self.match_started {
                    self.room_event(
                        LiveEvent::TeamsLock {
                            locked: !self.room.locked,
                        },
                        0,
                        false,
                    );
                }
            }
            Action::RoomResetAll => {
                if !self.match_started {
                    self.reset_team(Team::Blue);
                    self.reset_team(Team::Red);
                }
            }
            Action::RoomRec => {
                self.flush_host_activity();
                if self.recorder.is_none() {
                    if let Some(room) = self.current_room_state() {
                        match Recorder::new(room, self.recorder_frame()) {
                            Ok(recorder) => {
                                self.recorder = Some(recorder);
                                self.room.recording = true;
                                self.toast("Grabación iniciada");
                            }
                            Err(e) => self.toast(format!("No se pudo iniciar la grabación: {e}")),
                        }
                    } else {
                        self.toast("La grabación solo está disponible dentro de una sala");
                    }
                } else {
                    self.room.recording = false;
                    self.stop_recording();
                }
            }
            Action::RoomLink => {
                self.room_link = self.room.link.clone();
                self.dialog = Dialog::RoomLink;
                self.focus = Focus::None;
            }
            Action::RoomPickStadium => {
                self.stadium_selected = Some(self.stadium_index);
                self.dialog = Dialog::PickStadium;
            }
            Action::RoomJoinTeam(team) => {
                if let Some(id) = self.local {
                    self.room_event(
                        LiveEvent::PlayerTeamChange {
                            id: id as i32,
                            team,
                        },
                        0,
                        false,
                    );
                }
            }
            Action::RoomResetTeam(team) => {
                if !self.match_started {
                    self.reset_team(team);
                }
            }
            Action::RoomKick(id) => {
                self.kick = KickState {
                    player: id,
                    reason: String::new(),
                    ban: false,
                };
                self.room_player = Some(id);
                self.dialog = Dialog::KickPlayer;
                self.focus = Focus::KickReason;
            }
            Action::ConfirmKick => {
                self.kick_player(
                    self.kick.player,
                    Some(self.kick.reason.trim().to_string()),
                    self.kick.ban,
                );
                self.dialog = Dialog::None;
                self.focus = Focus::None;
            }
            Action::ToggleKickBan => {
                self.kick.ban = !self.kick.ban;
            }
            Action::RoomPlayerMenu(id) => {
                self.room_player = Some(id);
                self.dialog = Dialog::PlayerMenu;
                self.focus = Focus::None;
            }
            Action::RoomAdmin(id) => {
                if let Some(admin) = self
                    .game
                    .as_ref()
                    .and_then(|g| g.player(id))
                    .map(|p| !p.is_admin)
                {
                    self.room_event(
                        LiveEvent::PlayerAdminChange {
                            id: id as i32,
                            admin,
                        },
                        0,
                        false,
                    );
                }
            }
            Action::RoomSetTimeLimit(index) => self.room_event(
                LiveEvent::Limit {
                    kind: 1,
                    value: index.min(14) as i32,
                },
                0,
                false,
            ),
            Action::RoomSetScoreLimit(index) => self.room_event(
                LiveEvent::Limit {
                    kind: 0,
                    value: index.min(14) as i32,
                },
                0,
                false,
            ),
            Action::ToggleRoomMenu => {
                self.screen = match self.screen {
                    Screen::Room => Screen::Game,
                    _ => Screen::Room,
                };
                self.dialog = Dialog::None;
                self.focus = Focus::None;
            }
            Action::ReplayToggle => self.replay_toggle(),
            Action::ReplayRestart => self.replay_restart(),
            Action::ReplaySpeed(delta) => self.replay_change_speed(delta),
            Action::ReplayTarget(frame) => {
                self.replay_to(frame);
            }
            Action::ReplayStep(delta) => self.replay_step(delta),
            Action::ReplayExport => {
                self.focus = Focus::None;
                self.replay_export.load_options();
                self.replay_export.visible = true;
            }
            Action::ReplayExportUi(ReplayExportAction::Start) => {
                if self.replay_export.busy {
                    return;
                }
                self.commit_export_time();
                let options = self.replay_export.clone();
                let replay = self.replay.as_ref().map(|playback| playback.replay.clone());
                let result = match replay {
                    Some(replay) => crate::video_export::VideoExport::new(
                        replay,
                        &self.settings,
                        options.format,
                        options.resolution,
                        options.fps,
                        options.range,

                        options.from.round(),
                        options.to.round(),
                    ),
                    None => Err("No hay ningún replay abierto".into()),
                };
                match result {
                    Ok(job) => {
                        self.replay_export.visible = true;
                        self.replay_export.busy = true;
                        self.replay_export.progress = 0.0;
                        self.video_export = Some(job);
                    }
                    Err(error) => {
                        self.replay_export.progress = -1.;
                        self.toast(format!("No se pudo iniciar la exportación: {error}"));
                    }
                }
            }
            Action::ReplayExportUi(action) => self.replay_export_action(action),
            Action::Music(action) => {
                let focus = match action {
                    MusicUiAction::FocusQuery => Some(Focus::MusicQuery),
                    MusicUiAction::FocusDialog => Some(Focus::MusicDialog),
                    MusicUiAction::CancelDialog | MusicUiAction::ConfirmDialog => {
                        Some(Focus::MusicQuery)
                    }
                    _ => None,
                };
                if let Some(notice) = self.music.apply(action) {
                    self.toast(notice);
                }
                if let Some(focus) = focus {
                    self.focus = focus;
                }
            }
            Action::OpenPlugins => {
                self.publish_plugin_room();
                self.plugins.open();
                self.focus = Focus::None;
            }
            Action::Plugins(action) => {
                use PluginAction as P;

                if action.requires_host() && self.plugin_host_game().is_none() {
                    return;
                }

                if matches!(
                    action,
                    P::SaveScript
                        | P::DeleteScript(_)
                        | P::Toggle(..)
                        | P::SetValue { .. }
                        | P::CommitValue
                ) {
                    self.publish_plugin_room();
                }
                let next = match action {
                    P::NewScript | P::FocusName => Focus::PluginScriptName,
                    P::EditScript(_)
                    | P::FocusCode
                    | P::ClickCode { .. }
                    | P::ApplyCompletion(_) => Focus::PluginScriptCode,
                    P::EditValue(_) => Focus::PluginValue,
                    P::SaveScript | P::Scroll(..) => self.focus,
                    _ => Focus::None,
                };
                self.plugins.apply(action);
                self.focus = if self.plugins.editing()
                    || next == Focus::PluginValue && self.plugins.value_draft.is_some()
                {
                    next
                } else {
                    Focus::None
                };
            }
            Action::ReplayLeave => self.apply(Action::LeaveGame),
            Action::RetryRoomEntry => {
                if self.screen == Screen::Disconnected {
                    if let Some(id) = self.pending_join_code.take() {
                        self.start_join_id(id, "");
                        self.screen = Screen::Connecting;
                        self.connecting_log.clear();
                        self.connecting_log.push("Conectando...".into());
                    }
                }
            }
            Action::DisconnectedOk => {
                self.pending_join_code = None;
                self.screen = Screen::Rooms;
                self.dialog = Dialog::None;
                self.focus = Focus::None;
                self.finished_replay = None;
            }
            Action::SaveDisconnectedReplay => self.save_disconnected_replay(),
            Action::CopyRoomLink => {
                self.toast("Enlace de la sala copiado");
            }
            Action::RoomPasswordConfirm => {
                if let Some(id) = self.pending_join_code.clone() {
                    self.live.password =
                        Some((id.clone(), std::mem::take(&mut self.room_password)));
                    self.start_join_id(id, "");
                    self.focus = Focus::None;
                    self.screen = Screen::Connecting;
                    self.connecting_log.clear();
                    self.connecting_log.push("Conectando...".into());
                }
            }
            Action::UpdaterApply => self.updater.apply(),
            Action::OpenUrl(url) => {
                if let Err(error) = crate::platform::open_url(&url) {
                    self.toast(format!("No se pudo abrir el enlace: {error}"));
                }
            }
            Action::RestartApp => {
                // The new process reads the store as soon as it starts.
                crate::content::local_storage::flush_pending();
                match crate::platform::restart_app() {
                    Ok(()) => self.quit_requested = true,
                    Err(error) => self.toast(format!("No se pudo reiniciar la app: {error}")),
                }
            }
            Action::Toast(message) => self.toast(message),
        }
    }

    fn persistent_state(&self) -> settings_store::PersistentState {
        settings_store::PersistentState {
            settings: self.settings.clone(),
            favorite_rooms: self.favorite_rooms.clone(),
            favorites_only: self.favorites_only,
            nickname: self.nickname.clone(),
            country: self.country.clone(),
            sound_on: self.sound_on,
            show_fps: self.show_fps,
            volume: self.volume,
            header_hidden: self.header_hidden,
        }
    }

    fn save_settings(&mut self) {
        let state = self.persistent_state();
        settings_store::save(&state);
        let active = self.auth_profiles.active.clone();
        if let Some(profile) = self
            .auth_profiles
            .list
            .iter_mut()
            .find(|profile| profile.id == active)
        {
            let snapshot = settings_store::ProfileSnapshot::capture(state);
            if let Ok(raw) = serde_json::to_string(&snapshot) {
                profile.settings = raw;
            }
            profile.name = self.nickname.clone();
            if let Some(key) = self.auth_key.as_ref() {
                profile.key = key.as_str().to_string();
            }
        }
        crate::content::auth::save_profiles(&self.auth_profiles);
    }

    fn save_auth_profile(&mut self) {
        let Some(editor) = self.auth_editor.clone() else {
            return;
        };
        let name = editor.name.trim().to_string();
        if !layout::valid_nickname(&name) {
            self.toast("El nombre del perfil no es válido.");
            self.focus = Focus::AuthName;
            return;
        }
        let text = self
            .auth_key_input
            .trim()
            .trim_matches(|c| c == '"' || c == '\'');
        let key = match crate::content::auth::validate(text) {
            Ok(key) => key,
            Err(error) => {
                self.toast(format!("Private key no válida: {error}"));
                self.focus = Focus::AuthKey;
                return;
            }
        };
        let public = key.public_id().to_string();
        let duplicate = self.auth_profiles.list.iter().any(|profile| {
            Some(profile.id.as_str()) != editor.id.as_deref() && profile.id == public
        });
        if duplicate {
            self.toast("Esa auth ya está en otro perfil.");
            self.focus = Focus::AuthKey;
            return;
        }

        self.save_settings();
        match editor.id {
            Some(id) => {
                let active = self.auth_profiles.active == id;
                if let Some(profile) = self
                    .auth_profiles
                    .list
                    .iter_mut()
                    .find(|profile| profile.id == id)
                {
                    profile.id = public.clone();
                    profile.name = name.clone();
                    profile.key = key.as_str().to_string();
                }
                if active {
                    self.auth_profiles.active = public;
                    let _ = crate::content::auth::save(key.as_str());
                    self.auth_key = Some(key);
                    self.auth_key_error = false;
                    self.nickname = name;
                    self.save_settings();
                }
                crate::content::auth::save_profiles(&self.auth_profiles);
                self.toast("Perfil actualizado.");
            }
            None => {
                if self.auth_profiles.list.len() >= crate::content::auth::MAX_PROFILES {
                    self.toast("Máximo 4 perfiles de auth.");
                    return;
                }
                self.auth_profiles.list.push(crate::content::auth::AuthProfile {
                    id: public.clone(),
                    name: name.clone(),
                    key: key.as_str().to_string(),
                    settings: String::new(),
                });
                self.auth_profiles.active = public;
                let _ = crate::content::auth::save(key.as_str());
                self.auth_key = Some(key);
                self.auth_key_error = false;
                self.nickname = name;
                self.save_settings();
                self.toast("Perfil creado.");
            }
        }
        self.auth_editor = None;
        self.auth_key_input.clear();
        self.focus = Focus::None;
        self.reset_settings_scroll();
    }

    fn activate_auth_profile(&mut self, id: &str) {
        if self.auth_profiles.active == id {
            self.toast("Ese perfil ya está activo.");
            return;
        }
        let Some(target) = self
            .auth_profiles
            .list
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
        else {
            return;
        };
        self.save_settings();
        let tab = self.settings.tab;
        let snapshot = serde_json::from_str::<settings_store::ProfileSnapshot>(&target.settings).ok();
        if let Some(snapshot) = snapshot {
            snapshot.apply();
            let state = snapshot.state;
            self.settings = state.settings;
            self.settings.tab = tab;
            self.favorite_rooms = state.favorite_rooms;
            self.favorites_only = state.favorites_only;
            self.country = state.country;
            self.sound_on = state.sound_on;
            self.show_fps = state.show_fps;
            self.volume = state.volume;
            self.header_hidden = state.header_hidden;
        }
        self.profile_color = settings_view::load_color(AccentTarget::Card);
        self.name_tag = settings_view::load_color(AccentTarget::Name);
        self.nickname = target.name.clone();
        self.auth_profiles.active = id.to_string();
        match crate::content::auth::validate(&target.key) {
            Ok(key) => {
                let _ = crate::content::auth::save(key.as_str());
                self.auth_key = Some(key);
                self.auth_key_error = false;
            }
            Err(_) => {
                self.auth_key = None;
                self.auth_key_error = true;
            }
        }
        self.fake_ping = crate::content::local_storage::get("pandaFakePing")
            .and_then(|value| parse_fake_ping(&value, 99_999_999));
        self.fake_ping_input = self.fake_ping.map(|value| value.to_string()).unwrap_or_default();
        self.live.extrapolation = crate::content::local_storage::get("extrapolation")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(0)
            .clamp(-200, 1000) as f64
            * 0.06;
        self.save_settings();
        self.reset_settings_scroll();
        self.rooms.projection.take();
        self.toast(format!("Perfil '{}' activado.", target.name));
    }

    fn delete_auth_profile(&mut self, id: &str) {
        if self.auth_profiles.list.len() <= 1 {
            self.toast("Tiene que quedar al menos un perfil.");
            return;
        }
        let Some(remove_index) = self
            .auth_profiles
            .list
            .iter()
            .position(|profile| profile.id == id)
        else {
            return;
        };
        if self.auth_profiles.active == id {
            if let Some(replacement) = self
                .auth_profiles
                .list
                .iter()
                .enumerate()
                .find(|(index, _)| *index != remove_index)
                .map(|(_, profile)| profile.id.clone())
            {
                self.activate_auth_profile(&replacement);
            }
        }
        if let Some(index) = self
            .auth_profiles
            .list
            .iter()
            .position(|profile| profile.id == id)
        {
            self.auth_profiles.list.remove(index);
        }
        if !self
            .auth_profiles
            .list
            .iter()
            .any(|profile| profile.id == self.auth_profiles.active)
        {
            if let Some(first) = self.auth_profiles.list.first() {
                self.auth_profiles.active = first.id.clone();
            }
        }
        crate::content::auth::save_profiles(&self.auth_profiles);
        self.toast("Perfil borrado.");
    }

    pub fn auth_name_paste(&mut self, text: &str) {
        if let Some(editor) = &mut self.auth_editor {
            editor.name = layout::stored_nickname(
                text.chars().filter(|ch| !ch.is_control()).collect(),
            );
        }
    }

    pub fn chat(&self) -> &[ChatLine] {
        &self.chat
    }

    pub fn chat_input(&self) -> &str {
        self.chat_editor.text()
    }

    fn is_favorite(&self, name: &str) -> bool {
        self.favorite_rooms
            .iter()
            .any(|f| f == name.trim_matches(js::whitespace))
    }

    pub fn rooms(&self) -> &[RoomInfo] {
        &self.rooms.rooms
    }

    fn room_rows(&self) -> &RoomRows {
        self.rooms.projection.get_or_init(|| {
            let query = self.room_search.trim_matches(js::whitespace).to_lowercase();
            let (lat, lon) = self.room_coordinates();
            let mut players = 0;
            let mut rows = Vec::new();
            for (i, r) in self.rooms.rooms.iter().enumerate() {
                if (!self.filter_full && r.players >= r.max_players)
                    || (!self.filter_locked && r.password_protected)
                    || (!self.filter_empty && r.players == 0)
                    || (self.favorites_only && !self.is_favorite(&r.name))
                    || (!query.is_empty() && !r.name.to_lowercase().contains(&query))
                {
                    continue;
                }
                players += u32::from(r.players);
                rows.push((i, r.distance_km(lat, lon)));
            }
            rows.sort_by(|a, b| a.1.total_cmp(&b.1));
            RoomRows {
                indices: rows.into_iter().map(|(i, _)| i).collect(),
                players,
            }
        })
    }

    fn visible_rooms(&self) -> &[usize] {
        &self.room_rows().indices
    }

    pub fn rooms_status(&self) -> (bool, Option<&str>, usize) {
        match &self.rooms.status {
            RoomsStatus::Idle => (false, None, 0),
            RoomsStatus::Loading => (true, None, self.rooms.rooms.len()),
            RoomsStatus::Ready => (false, None, self.rooms.rooms.len()),
            RoomsStatus::Error(error) => {
                (false, Some(error.as_str()), self.rooms.rooms.len())
            }
        }
    }

    pub fn room_refresh_blocked(&self) -> bool {
        room_refresh_blocked(
            self.rooms.refresh_in_flight,
            self.rooms.refresh_allowed_at,
            Instant::now(),
        )
    }

    pub fn room_refresh_wait_seconds(&self) -> Option<u64> {
        let remaining = self
            .rooms
            .rate_limit_until?
            .saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return None;
        }
        let seconds = remaining.as_secs();
        Some(if remaining.subsec_nanos() == 0 {
            seconds
        } else {
            seconds.saturating_add(1)
        })
    }

    pub(super) fn room_coordinates(&self) -> (f64, f64) {
        self.settings
            .location_override
            .and_then(|i| countries::COUNTRIES.get(i))
            .map_or((self.rooms.geo.latitude, self.rooms.geo.longitude), |c| {
                (f64::from(c.2), f64::from(c.3))
            })
    }

    pub fn selected_room(&self) -> Option<usize> {
        self.rooms
            .selected
            .filter(|i| self.visible_rooms().contains(i))
    }

    pub fn room_scroll(&self) -> f32 {
        self.rooms.scroll
    }

    pub fn dialog_alpha(&self) -> f32 {
        if anim::reduced() {
            1.0
        } else {
            smoothstep(self.dialog_started.elapsed().as_secs_f32() / 0.22)
        }
    }

    pub(super) fn dialog_slide(&self) -> f32 {
        ((1. - self.dialog_alpha()) * 6.).round()
    }

    pub fn screen_alpha(&self) -> f32 {
        if anim::reduced() {
            1.0
        } else {
            1. - (1. - (self.screen_started.elapsed().as_secs_f32() / 0.20).min(1.)).powi(3)
        }
    }

    pub fn join_status(&self) -> &JoinStatus {
        &self.live.status
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn captcha_sitekey(&self) -> &str {
        &self.captcha_sitekey
    }

    pub fn captcha_cf_sitekey(&self) -> Option<&str> {
        self.captcha_cf_sitekey.as_deref()
    }

    pub fn captcha_active(&self) -> bool {
        self.captcha_active
    }

    pub fn captcha_error(&self) -> Option<&str> {
        self.captcha_error.as_deref()
    }

    pub fn is_hosting(&self) -> bool {
        self.pending_host.is_some()
    }
}
