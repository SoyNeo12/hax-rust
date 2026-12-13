use hb_core::{CollisionFlag, Stadium, Team, Vec2};

use crate::compression::{deflate_raw, inflate_raw};
use crate::error::ProtoError;
use crate::reader::Reader;
use crate::replay::{
    encode_stadium, parse_room_state, parse_stadium, team_from_id, write_room_state, DiscState,
    GameState, RoomState, TeamColors,
};
use crate::writer::Writer;

pub const HOST_ACCEPT: u8 = 0;
pub const HOST_FULL_STATE: u8 = 1;
pub const HOST_FRAME: u8 = 2;
pub const HOST_PING: u8 = 3;
pub const HOST_PING_DATA: u8 = 4;
pub const HOST_KICK_BAN: u8 = 5;
pub const HOST_EVENT: u8 = 6;

pub const CLIENT_ACCEPT_REPLY: u8 = 0;
pub const CLIENT_ACTION: u8 = 1;
pub const CLIENT_PING: u8 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct FullState {

    pub local_id: u16,

    pub frame: u32,

    pub tick: u32,

    pub lead: u32,

    pub room: RoomState,

    pub frames: Vec<FrameRecord>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameRecord {
    pub frame: u32,
    pub delta: u32,

    pub id: u16,
    pub tick: u32,
    pub event: LiveEvent,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostMessage {

    Accept(Option<Vec<u8>>),
    FullState(FullState),
    Frame(FrameRecord),
    Ping {
        frame: u32,
        tick: u32,
    },
    PingData {
        sent: f64,
        received: f64,
    },
    KickBan {
        banned: bool,
        reason: String,
        by: Option<String>,
    },
    Event(LiveEvent),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClientMessage {
    AcceptReply {
        data: Option<Vec<u8>>,
        extra: Vec<u8>,
    },
    Action {
        frame: u32,
        action_id: u32,
        event: LiveEvent,
    },
    Ping {
        timestamp: f64,
        value: u32,
    },
}

pub fn decode_host_message(data: &[u8]) -> Result<HostMessage, ProtoError> {
    let (&kind, rest) = data
        .split_first()
        .ok_or_else(|| ProtoError::InvalidPayload("empty data-channel message".into()))?;
    let mut reader = Reader::new(rest, false);
    match kind {
        HOST_ACCEPT => {

            if reader.remaining() == 0 {
                return Ok(HostMessage::Accept(None));
            }
            let len = reader.varint_usize()?;
            if len == 0 {
                Ok(HostMessage::Accept(None))
            } else {
                Ok(HostMessage::Accept(Some(reader.bytes(len)?.to_vec())))
            }
        }
        HOST_FULL_STATE => {
            let inflated = inflate_raw(rest)?;
            decode_full_state(&inflated)
        }
        HOST_FRAME => Ok(HostMessage::Frame(decode_frame_record(&mut reader)?)),
        HOST_PING => Ok(HostMessage::Ping {
            frame: reader.u32()?,
            tick: reader.u32()?,
        }),
        HOST_PING_DATA => Ok(HostMessage::PingData {
            sent: reader.f64()?,
            received: reader.f64()?,
        }),
        HOST_KICK_BAN => {
            let banned = reader.bool()?;
            let reason = reader.string()?;
            let by = if reader.remaining() > 0 {
                Some(reader.string()?)
            } else {
                None
            };
            Ok(HostMessage::KickBan { banned, reason, by })
        }
        HOST_EVENT => Ok(HostMessage::Event(decode_event(&mut reader)?)),
        other => Err(ProtoError::InvalidPayload(format!(
            "unknown host message kind {other}"
        ))),
    }
}

pub fn decode_client_message(data: &[u8]) -> Result<ClientMessage, ProtoError> {
    let (&kind, rest) = data
        .split_first()
        .ok_or_else(|| ProtoError::InvalidPayload("empty data-channel message".into()))?;
    let mut reader = Reader::new(rest, false);
    match kind {
        CLIENT_ACCEPT_REPLY => {
            let data_len = reader.varint_usize()?;
            let data = if data_len == 0 {
                None
            } else {
                Some(reader.bytes(data_len)?.to_vec())
            };
            let extra_len = reader.varint_usize()?;
            let extra = reader.bytes(extra_len)?.to_vec();
            Ok(ClientMessage::AcceptReply { data, extra })
        }
        CLIENT_ACTION => Ok(ClientMessage::Action {
            frame: reader.u32()?,
            action_id: reader.u32()?,
            event: decode_event(&mut reader)?,
        }),
        CLIENT_PING => Ok(ClientMessage::Ping {
            timestamp: reader.f64()?,
            value: reader.varint()? as u32,
        }),
        other => Err(ProtoError::InvalidPayload(format!(
            "unknown client message kind {other}"
        ))),
    }
}

pub fn encode_client_message(message: &ClientMessage) -> Result<Vec<u8>, ProtoError> {
    let mut writer = Writer::new(false);
    match message {
        ClientMessage::AcceptReply { data, extra } => {
            writer.u8(CLIENT_ACCEPT_REPLY);
            match data {
                Some(bytes) => {
                    writer.varint(bytes.len() as u64);
                    writer.bytes(bytes);
                }
                None => {
                    writer.varint(0);
                }
            }
            writer.varint(extra.len() as u64);
            writer.bytes(extra);
        }
        ClientMessage::Action {
            frame,
            action_id,
            event,
        } => {
            writer.u8(CLIENT_ACTION);
            writer.u32(*frame);
            writer.u32(*action_id);
            encode_event(&mut writer, event)?;
        }
        ClientMessage::Ping { timestamp, value } => {
            writer.u8(CLIENT_PING);
            writer.f64(*timestamp);
            writer.varint(*value as u64);
        }
    }
    Ok(writer.into_bytes())
}

pub fn encode_host_message(message: &HostMessage) -> Result<Vec<u8>, ProtoError> {
    let mut writer = Writer::new(false);
    match message {
        HostMessage::Accept(data) => {
            writer.u8(HOST_ACCEPT);
            match data {
                Some(bytes) => {
                    writer.varint(bytes.len() as u64);
                    writer.bytes(bytes);
                }
                None => {
                    writer.varint(0);
                }
            }
        }
        HostMessage::FullState(state) => {
            writer.u8(HOST_FULL_STATE);
            let mut payload = Writer::new(false);
            payload.u16(state.local_id);
            payload.u32(state.frame);
            payload.u32(state.tick);
            payload.varint(state.lead as u64);
            write_room_state(&mut payload, &state.room);
            for record in &state.frames {
                encode_frame_record(&mut payload, record)?;
            }
            writer.bytes(&deflate_raw(payload.as_slice())?);
        }
        HostMessage::Frame(record) => {
            writer.u8(HOST_FRAME);
            encode_frame_record(&mut writer, record)?;
        }
        HostMessage::Ping { frame, tick } => {
            writer.u8(HOST_PING);
            writer.u32(*frame);
            writer.u32(*tick);
        }
        HostMessage::PingData { sent, received } => {
            writer.u8(HOST_PING_DATA);
            writer.f64(*sent);
            writer.f64(*received);
        }
        HostMessage::KickBan { banned, reason, by } => {
            writer.u8(HOST_KICK_BAN);
            writer.bool(*banned);
            writer.string(reason);

            writer.string(by.as_deref().unwrap_or(""));
        }
        HostMessage::Event(event) => {
            writer.u8(HOST_EVENT);
            encode_event(&mut writer, event)?;
        }
    }
    Ok(writer.into_bytes())
}

fn decode_full_state(data: &[u8]) -> Result<HostMessage, ProtoError> {
    let mut reader = Reader::new(data, false);
    let local_id = reader.u16()?;
    let frame = reader.u32()?;
    let tick = reader.u32()?;
    let lead = reader.varint()? as u32;
    let room = parse_room_state(&mut reader)?;
    let mut frames = Vec::new();
    while reader.remaining() > 0 {
        frames.push(decode_frame_record(&mut reader)?);
    }
    Ok(HostMessage::FullState(FullState {
        local_id,
        frame,
        tick,
        lead,
        room,
        frames,
    }))
}

fn decode_frame_record(reader: &mut Reader<'_>) -> Result<FrameRecord, ProtoError> {
    Ok(FrameRecord {
        frame: reader.u32()?,
        delta: reader.varint()? as u32,
        id: reader.u16()?,
        tick: reader.u32()?,
        event: decode_event(reader)?,
    })
}

fn encode_frame_record(writer: &mut Writer, record: &FrameRecord) -> Result<(), ProtoError> {
    writer.u32(record.frame);
    writer.varint(record.delta as u64);
    writer.u16(record.id);
    writer.u32(record.tick);
    encode_event(writer, &record.event)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EventKind {

    Chat = 0,

    Avatar = 1,

    Raw = 2,

    PlayerInput = 3,

    PlayerChat = 4,

    PlayerJoin = 5,

    PlayerLeave = 6,

    GameStart = 7,

    GameStop = 8,

    Pause = 9,

    Limit = 10,

    StadiumChange = 11,

    PlayerTeamChange = 12,

    TeamsLock = 13,

    PlayerAdminChange = 14,

    AutoTeam = 15,

    PlayerAvatar = 16,

    PingList = 17,

    PlayerCountry = 18,

    TeamColors = 19,

    PlayerOrder = 20,

    KickRate = 21,

    PlayerAvatarUrl = 22,

    DiscProperties = 23,
}

impl EventKind {
    pub fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => Self::Chat,
            1 => Self::Avatar,
            2 => Self::Raw,
            3 => Self::PlayerInput,
            4 => Self::PlayerChat,
            5 => Self::PlayerJoin,
            6 => Self::PlayerLeave,
            7 => Self::GameStart,
            8 => Self::GameStop,
            9 => Self::Pause,
            10 => Self::Limit,
            11 => Self::StadiumChange,
            12 => Self::PlayerTeamChange,
            13 => Self::TeamsLock,
            14 => Self::PlayerAdminChange,
            15 => Self::AutoTeam,
            16 => Self::PlayerAvatar,
            17 => Self::PingList,
            18 => Self::PlayerCountry,
            19 => Self::TeamColors,
            20 => Self::PlayerOrder,
            21 => Self::KickRate,
            22 => Self::PlayerAvatarUrl,
            23 => Self::DiscProperties,
            _ => return None,
        })
    }

    pub fn id(self) -> u8 {
        self as u8
    }
}

#[derive(Clone, Debug)]
pub enum LiveEvent {
    Chat {
        message: String,
        color: i32,
        style: u8,
        ln: u8,
    },
    Avatar {
        value: u8,
    },
    Raw {
        data: Vec<u8>,
    },
    PlayerInput {
        input: u32,
    },
    PlayerChat {
        message: String,
    },
    PlayerJoin {
        id: i32,
        name: Option<String>,
        country: Option<String>,
        flag: Option<String>,
    },
    PlayerLeave {
        id: i32,
        reason: Option<String>,
        banned: bool,
    },
    GameStart,
    GameStop,
    Pause {
        paused: bool,
    },
    Limit {
        kind: i32,
        value: i32,
    },
    StadiumChange {
        stadium: Stadium,
    },
    PlayerTeamChange {
        id: i32,
        team: Team,
    },
    TeamsLock {
        locked: bool,
    },
    PlayerAdminChange {
        id: i32,
        admin: bool,
    },
    AutoTeam,
    PlayerAvatar {
        enabled: bool,
    },
    PingList {
        values: Vec<u32>,
    },
    PlayerCountry {
        country: Option<String>,
    },
    TeamColors {
        team: Team,
        colors: TeamColors,
    },
    PlayerOrder {
        append: bool,
        ids: Vec<i32>,
    },
    KickRate {
        min: i32,
        rate: i32,
        max: i32,
    },
    PlayerAvatarUrl {
        avatar: Option<String>,
        id: i32,
    },
    DiscProperties {
        disc: i32,
        player: bool,
        floats: [Option<f32>; 10],
        ints: [Option<i32>; 3],
    },
}

impl PartialEq for LiveEvent {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {

            (Self::StadiumChange { stadium: a }, Self::StadiumChange { stadium: b }) => {
                crate::replay::stadium_eq(a, b)
            }
            _ => {
                let mut left = Writer::new(false);
                let mut right = Writer::new(false);
                encode_event(&mut left, self).is_ok()
                    && encode_event(&mut right, other).is_ok()
                    && left.as_slice() == right.as_slice()
            }
        }
    }
}

impl LiveEvent {
    pub fn kind(&self) -> EventKind {
        match self {
            Self::Chat { .. } => EventKind::Chat,
            Self::Avatar { .. } => EventKind::Avatar,
            Self::Raw { .. } => EventKind::Raw,
            Self::PlayerInput { .. } => EventKind::PlayerInput,
            Self::PlayerChat { .. } => EventKind::PlayerChat,
            Self::PlayerJoin { .. } => EventKind::PlayerJoin,
            Self::PlayerLeave { .. } => EventKind::PlayerLeave,
            Self::GameStart => EventKind::GameStart,
            Self::GameStop => EventKind::GameStop,
            Self::Pause { .. } => EventKind::Pause,
            Self::Limit { .. } => EventKind::Limit,
            Self::StadiumChange { .. } => EventKind::StadiumChange,
            Self::PlayerTeamChange { .. } => EventKind::PlayerTeamChange,
            Self::TeamsLock { .. } => EventKind::TeamsLock,
            Self::PlayerAdminChange { .. } => EventKind::PlayerAdminChange,
            Self::AutoTeam => EventKind::AutoTeam,
            Self::PlayerAvatar { .. } => EventKind::PlayerAvatar,
            Self::PingList { .. } => EventKind::PingList,
            Self::PlayerCountry { .. } => EventKind::PlayerCountry,
            Self::TeamColors { .. } => EventKind::TeamColors,
            Self::PlayerOrder { .. } => EventKind::PlayerOrder,
            Self::KickRate { .. } => EventKind::KickRate,
            Self::PlayerAvatarUrl { .. } => EventKind::PlayerAvatarUrl,
            Self::DiscProperties { .. } => EventKind::DiscProperties,
        }
    }
}

pub const PLAYER_CHAT_UNITS: usize = 140;
pub const ANNOUNCEMENT_UNITS: usize = 1000;

pub fn decode_event(reader: &mut Reader<'_>) -> Result<LiveEvent, ProtoError> {
    let id = reader.u8()?;
    let kind = EventKind::from_id(id)
        .ok_or_else(|| ProtoError::InvalidPayload(format!("unknown event id {id}")))?;
    Ok(match kind {
        EventKind::Chat => LiveEvent::Chat {
            message: reader.limited_string(ANNOUNCEMENT_UNITS)?,
            color: reader.i32()?,
            style: reader.u8()?,
            ln: reader.u8()?,
        },
        EventKind::Avatar => LiveEvent::Avatar {
            value: reader.u8()?,
        },
        EventKind::Raw => {
            let len = reader.varint_usize()?;
            LiveEvent::Raw {
                data: reader.bytes(len)?.to_vec(),
            }
        }
        EventKind::PlayerInput => LiveEvent::PlayerInput {
            input: reader.u32()?,
        },
        EventKind::PlayerChat => LiveEvent::PlayerChat {
            message: reader.limited_string(PLAYER_CHAT_UNITS)?,
        },
        EventKind::PlayerJoin => LiveEvent::PlayerJoin {
            id: reader.i32()?,
            name: reader.nullable_string()?,
            country: reader.nullable_string()?,
            flag: reader.nullable_string()?,
        },
        EventKind::PlayerLeave => LiveEvent::PlayerLeave {
            id: reader.i32()?,
            reason: reader.nullable_string()?,
            banned: reader.bool()?,
        },
        EventKind::GameStart => LiveEvent::GameStart,
        EventKind::GameStop => LiveEvent::GameStop,
        EventKind::Pause => LiveEvent::Pause {
            paused: reader.bool()?,
        },
        EventKind::Limit => LiveEvent::Limit {
            kind: reader.i32()?,
            value: reader.i32()?,
        },
        EventKind::StadiumChange => {
            let len = reader.u16()? as usize;
            let compressed = reader.bytes(len)?;
            let inflated = inflate_raw(compressed)?;
            let mut stadium_reader = Reader::new(&inflated, false);
            LiveEvent::StadiumChange {
                stadium: parse_stadium(&mut stadium_reader)?,
            }
        }
        EventKind::PlayerTeamChange => LiveEvent::PlayerTeamChange {
            id: reader.i32()?,
            team: team_from_id(reader.i8()? as u8),
        },
        EventKind::TeamsLock => LiveEvent::TeamsLock {
            locked: reader.bool()?,
        },
        EventKind::PlayerAdminChange => LiveEvent::PlayerAdminChange {
            id: reader.i32()?,
            admin: reader.bool()?,
        },
        EventKind::AutoTeam => LiveEvent::AutoTeam,
        EventKind::PlayerAvatar => LiveEvent::PlayerAvatar {
            enabled: reader.bool()?,
        },
        EventKind::PingList => {
            let count = reader.varint_usize()?;
            let mut values = Vec::with_capacity(count);
            for _ in 0..count {
                values.push(reader.varint()? as u32);
            }
            LiveEvent::PingList { values }
        }
        EventKind::PlayerCountry => LiveEvent::PlayerCountry {
            country: reader.nullable_string()?,
        },
        EventKind::TeamColors => {
            let team = team_from_id(reader.i8()? as u8);
            let angle = reader.u8()?;
            let text = reader.i32()?;
            let count = reader.u8()? as usize;
            if count > 3 {
                return Err(ProtoError::InvalidPayload(
                    "team colour palette has more than 3 colours".into(),
                ));
            }
            let mut colors = Vec::with_capacity(count);
            for _ in 0..count {
                colors.push(reader.i32()?);
            }
            LiveEvent::TeamColors {
                team,
                colors: TeamColors {
                    angle,
                    text,
                    colors,
                },
            }
        }
        EventKind::PlayerOrder => {
            let append = reader.bool()?;
            let count = reader.u8()? as usize;
            let mut ids = Vec::with_capacity(count);
            for _ in 0..count {
                ids.push(reader.i32()?);
            }
            LiveEvent::PlayerOrder { append, ids }
        }
        EventKind::KickRate => LiveEvent::KickRate {
            min: reader.i32()?,
            rate: reader.i32()?,
            max: reader.i32()?,
        },
        EventKind::PlayerAvatarUrl => LiveEvent::PlayerAvatarUrl {
            avatar: reader.nullable_string()?,
            id: reader.i32()?,
        },
        EventKind::DiscProperties => {
            let disc = reader.i32()?;
            let player = reader.bool()?;
            let flags = reader.u16()?;
            let mut floats = [None; 10];
            for (index, slot) in floats.iter_mut().enumerate() {
                if flags & (1 << index) != 0 {
                    *slot = Some(reader.f32()?);
                }
            }
            let mut ints = [None; 3];
            for (index, slot) in ints.iter_mut().enumerate() {
                if flags & (1 << (10 + index)) != 0 {
                    *slot = Some(reader.i32()?);
                }
            }
            LiveEvent::DiscProperties {
                disc,
                player,
                floats,
                ints,
            }
        }
    })
}

pub fn encode_event(writer: &mut Writer, event: &LiveEvent) -> Result<(), ProtoError> {
    writer.u8(event.kind().id());
    match event {
        LiveEvent::Chat {
            message,
            color,
            style,
            ln,
        } => {
            writer.string_prefix(message, ANNOUNCEMENT_UNITS);
            writer.i32(*color);
            writer.u8(*style);
            writer.u8(*ln);
        }
        LiveEvent::Avatar { value } => {
            writer.u8(*value);
        }
        LiveEvent::Raw { data } => {
            writer.varint(data.len() as u64);
            writer.bytes(data);
        }
        LiveEvent::PlayerInput { input } => {
            writer.u32(*input);
        }
        LiveEvent::PlayerChat { message } => {
            writer.string_prefix(message, PLAYER_CHAT_UNITS);
        }
        LiveEvent::PlayerJoin {
            id,
            name,
            country,
            flag,
        } => {
            writer.i32(*id);
            writer.nullable_string(name.as_deref());
            writer.nullable_string(country.as_deref());
            writer.nullable_string(flag.as_deref());
        }
        LiveEvent::PlayerLeave { id, reason, banned } => {
            writer.i32(*id);
            writer.nullable_string(reason.as_deref());
            writer.bool(*banned);
        }
        LiveEvent::GameStart | LiveEvent::GameStop | LiveEvent::AutoTeam => {}
        LiveEvent::Pause { paused } => {
            writer.bool(*paused);
        }
        LiveEvent::Limit { kind, value } => {
            writer.i32(*kind);
            writer.i32(*value);
        }
        LiveEvent::StadiumChange { stadium } => {
            let payload = deflate_raw(encode_stadium(stadium).as_slice())?;
            let len = u16::try_from(payload.len())
                .map_err(|_| ProtoError::InvalidPayload("stadium payload too large".to_string()))?;
            writer.u16(len);
            writer.bytes(&payload);
        }
        LiveEvent::PlayerTeamChange { id, team } => {
            writer.i32(*id);
            writer.i8(team_id(*team) as i8);
        }
        LiveEvent::TeamsLock { locked } => {
            writer.bool(*locked);
        }
        LiveEvent::PlayerAdminChange { id, admin } => {
            writer.i32(*id);
            writer.bool(*admin);
        }
        LiveEvent::PlayerAvatar { enabled } => {
            writer.bool(*enabled);
        }
        LiveEvent::PingList { values } => {
            writer.varint(values.len() as u64);
            for value in values {
                writer.varint(*value as u64);
            }
        }
        LiveEvent::PlayerCountry { country } => {
            writer.nullable_string(country.as_deref());
        }
        LiveEvent::TeamColors { team, colors } => {
            writer.i8(team_id(*team) as i8);
            writer.u8(colors.angle);
            writer.i32(colors.text);
            writer.u8(colors.colors.len() as u8);
            for color in &colors.colors {
                writer.i32(*color);
            }
        }
        LiveEvent::PlayerOrder { append, ids } => {
            writer.bool(*append);
            writer.u8(ids.len() as u8);
            for id in ids {
                writer.i32(*id);
            }
        }
        LiveEvent::KickRate { min, rate, max } => {
            writer.i32(*min);
            writer.i32(*rate);
            writer.i32(*max);
        }
        LiveEvent::PlayerAvatarUrl { avatar, id } => {
            writer.nullable_string(avatar.as_deref());
            writer.i32(*id);
        }
        LiveEvent::DiscProperties {
            disc,
            player,
            floats,
            ints,
        } => {
            writer.i32(*disc);
            writer.bool(*player);
            let mut flags = 0u16;
            for (index, value) in floats.iter().enumerate() {
                if value.is_some() {
                    flags |= 1 << index;
                }
            }
            for (index, value) in ints.iter().enumerate() {
                if value.is_some() {
                    flags |= 1 << (10 + index);
                }
            }
            writer.u16(flags);
            for value in floats.iter().flatten() {
                writer.f32(*value);
            }
            for value in ints.iter().flatten() {
                writer.i32(*value);
            }
        }
    }
    Ok(())
}

fn team_id(team: Team) -> u8 {
    match team {
        Team::Red => 1,
        Team::Blue => 2,
        Team::Spectator => 0,
    }
}

pub fn discs_from_state(state: &GameState) -> Vec<DiscState> {
    state.discs.clone()
}

pub fn ball_from_state(state: &GameState) -> Option<DiscState> {
    state.discs.first().copied()
}

pub fn disc_position(disc: &DiscState) -> Vec2 {
    disc.pos
}

pub fn collision_flags(value: i32) -> CollisionFlag {
    CollisionFlag(value as u32)
}

