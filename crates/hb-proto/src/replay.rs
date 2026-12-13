use hb_core::{
    segment_shape, tessellate_segment, Background, BackgroundKind, CameraFollow, CollisionFlag,
    DiscDef, Goal, Joint, KickoffReset, Plane, PlayerPhysics, Rgba, Segment, Stadium, Team, Vec2,
    Vertex,
};

use crate::compression::inflate_raw;
use crate::error::ProtoError;
use crate::live::{decode_event, encode_event, LiveEvent};
use crate::reader::Reader;
use crate::writer::Writer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalMarker {
    pub frame_no: u32,
    pub team_id: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReplayPlayer {
    pub is_admin: bool,
    pub avatar_number: i32,
    pub avatar: Option<String>,
    pub headless_avatar: Option<String>,
    pub sync: bool,
    pub flag: Option<String>,
    pub metadata: i32,
    pub name: Option<String>,
    pub input: i32,
    pub id: u32,
    pub is_kicking: bool,
    pub kick_rate_max_tick_counter: i16,
    pub kick_rate_min_tick_counter: u8,
    pub team: Team,
    pub disc_index: i16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiscState {
    pub pos: Vec2,
    pub speed: Vec2,
    pub gravity: Vec2,
    pub radius: f64,
    pub b_coef: f64,
    pub inv_mass: f64,
    pub damping: f64,
    pub color: Rgba,
    pub c_mask: CollisionFlag,
    pub c_group: CollisionFlag,
}

#[derive(Clone, Debug, PartialEq)]
pub struct GameState {
    pub discs: Vec<DiscState>,
    pub goal_tick_counter: i32,
    pub state: i32,
    pub red_score: i32,
    pub blue_score: i32,
    pub time_elapsed: f64,
    pub pause_game_tick_counter: i32,
    pub goal_conceding_team: u8,
}

pub use hb_core::physics::TeamColors;

#[derive(Clone, Debug)]
pub struct RoomState {
    pub name: Option<String>,
    pub teams_locked: bool,
    pub score_limit: i32,
    pub time_limit: i32,
    pub kick_rate_max: i16,
    pub kick_rate_rate: u8,
    pub kick_rate_min: u8,
    pub stadium: Stadium,
    pub game_state: Option<GameState>,
    pub players: Vec<ReplayPlayer>,
    pub red_team_colors: TeamColors,
    pub blue_team_colors: TeamColors,
}

impl PartialEq for RoomState {
    fn eq(&self, other: &Self) -> bool {

        self.name == other.name
            && self.teams_locked == other.teams_locked
            && self.score_limit == other.score_limit
            && self.time_limit == other.time_limit
            && self.kick_rate_max == other.kick_rate_max
            && self.kick_rate_rate == other.kick_rate_rate
            && self.kick_rate_min == other.kick_rate_min
            && stadium_eq(&self.stadium, &other.stadium)
            && self.game_state == other.game_state
            && self.players == other.players
            && self.red_team_colors == other.red_team_colors
            && self.blue_team_colors == other.blue_team_colors
    }
}

pub(crate) fn stadium_eq(a: &Stadium, b: &Stadium) -> bool {
    a.name == b.name
        && a.width == b.width
        && a.height == b.height
        && a.vertexes.len() == b.vertexes.len()
        && a.segments.len() == b.segments.len()
        && a.planes.len() == b.planes.len()
        && a.joints.len() == b.joints.len()
        && a.goals.len() == b.goals.len()
        && a.discs.len() == b.discs.len()
}

#[derive(Clone, Debug)]
pub struct ReplayData {
    pub version: u32,
    pub total_frames: u32,
    pub goal_markers: Vec<GoalMarker>,
    pub room: RoomState,

    pub events: Vec<ReplayEvent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReplayEvent {

    pub frame: u32,

    pub player_id: u16,
    pub event: LiveEvent,
}

pub fn decode_replay(bytes: &[u8]) -> Result<ReplayData, ProtoError> {
    if bytes.len() < 12 {
        return Err(ProtoError::UnexpectedEof);
    }
    if &bytes[0..4] != b"HBR2" {
        return Err(ProtoError::InvalidPayload(format!(
            "bad replay magic {:?}",
            &bytes[0..4]
        )));
    }
    let version = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let total_frames = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);

    let inflated = inflate_raw(&bytes[12..])?;
    let mut reader = Reader::new(&inflated, false);

    let goal_count = reader.u16()? as usize;
    let mut goal_markers = Vec::with_capacity(goal_count);
    let mut goal_frame = 0u32;
    for _ in 0..goal_count {
        let delta = reader.varint()? as u32;
        goal_frame = goal_frame
            .checked_add(delta)
            .ok_or_else(|| ProtoError::InvalidPayload("goal frame overflow".into()))?;
        goal_markers.push(GoalMarker {
            frame_no: goal_frame,
            team_id: reader.u8()?,
        });
    }

    let room = parse_room_state(&mut reader)?;
    let events = parse_replay_events(&mut reader)?;
    Ok(ReplayData {
        version,
        total_frames,
        goal_markers,
        room,
        events,
    })
}

fn parse_replay_events(reader: &mut Reader<'_>) -> Result<Vec<ReplayEvent>, ProtoError> {
    let mut events = Vec::new();
    let mut frame = 0u32;
    while reader.remaining() > 0 {
        let delta = reader.varint()? as u32;
        frame = frame
            .checked_add(delta)
            .ok_or_else(|| ProtoError::InvalidPayload("event frame overflow".into()))?;
        let player_id = reader.u16()?;
        let event = decode_event(reader)?;
        events.push(ReplayEvent {
            frame,
            player_id,
            event,
        });
    }
    Ok(events)
}

pub fn write_replay_event(
    out: &mut Writer,
    delta: u32,
    player_id: u16,
    event: &LiveEvent,
) -> Result<(), ProtoError> {
    out.varint(delta.into()).u16(player_id);
    encode_event(out, event)
}

pub fn encode_replay_events(events: &[ReplayEvent]) -> Vec<u8> {
    let mut writer = Writer::new(false);
    let mut last = 0;
    for r in events {
        let _ = write_replay_event(
            &mut writer,
            r.frame.saturating_sub(last),
            r.player_id,
            &r.event,
        );
        last = r.frame;
    }
    writer.into_bytes()
}

pub fn write_replay_stream(
    mut out: impl std::io::Write,
    version: u32,
    total_frames: u32,
    goals: &[GoalMarker],
    room: &RoomState,
    mut events: impl std::io::Read,
) -> std::io::Result<()> {
    use std::io::{self, Write};
    let count = u16::try_from(goals.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "too many HBR2 goal markers"))?;
    out.write_all(b"HBR2")?;
    out.write_all(&version.to_be_bytes())?;
    out.write_all(&total_frames.to_be_bytes())?;
    let mut zip = flate2::write::DeflateEncoder::new(out, flate2::Compression::default());
    let mut prefix = Writer::new(false);
    prefix.u16(count);
    let mut last = 0;
    for marker in goals {
        prefix
            .varint(marker.frame_no.saturating_sub(last).into())
            .u8(marker.team_id);
        last = marker.frame_no;
    }
    write_room_state(&mut prefix, room);
    zip.write_all(prefix.as_slice())?;
    drop(prefix);
    io::copy(&mut events, &mut zip)?;
    zip.finish()?.flush()
}

pub fn encode_replay(replay: &ReplayData) -> Result<Vec<u8>, ProtoError> {
    let mut events = Writer::new(false);
    let mut last = 0;
    for r in &replay.events {
        write_replay_event(
            &mut events,
            r.frame.saturating_sub(last),
            r.player_id,
            &r.event,
        )?;
        last = r.frame;
    }
    let mut out = Vec::new();
    write_replay_stream(
        &mut out,
        replay.version,
        replay.total_frames,
        &replay.goal_markers,
        &replay.room,
        events.as_slice(),
    )
    .map_err(|e| ProtoError::Compression(e.to_string()))?;
    Ok(out)
}

pub fn decode_live_room_state(bytes: &[u8]) -> Result<RoomState, ProtoError> {

    let mut reader = Reader::new(bytes, false);
    parse_room_state(&mut reader)
}

pub(crate) fn parse_room_state(reader: &mut Reader<'_>) -> Result<RoomState, ProtoError> {
    let name = reader.nullable_string()?;
    let teams_locked = reader.u8()? != 0;
    let score_limit = reader.i32()?;
    let time_limit = reader.i32()?;
    let kick_rate_max = reader.i16()?;
    let kick_rate_rate = reader.u8()?;
    let kick_rate_min = reader.u8()?;

    let stadium = parse_stadium(reader)?;
    let game_state = parse_optional_game_state(reader)?;
    let players = parse_players(reader)?;
    let red_team_colors = parse_team_colors(reader)?;
    let blue_team_colors = parse_team_colors(reader)?;

    Ok(RoomState {
        name,
        teams_locked,
        score_limit,
        time_limit,
        kick_rate_max,
        kick_rate_rate,
        kick_rate_min,
        stadium,
        game_state,
        players,
        red_team_colors,
        blue_team_colors,
    })
}

fn parse_optional_game_state(reader: &mut Reader<'_>) -> Result<Option<GameState>, ProtoError> {
    if reader.u8()? == 0 {
        return Ok(None);
    }
    Ok(Some(parse_game_state(reader)?))
}

pub(crate) fn parse_game_state(reader: &mut Reader<'_>) -> Result<GameState, ProtoError> {
    let disc_count = reader.u8()? as usize;
    let mut discs = Vec::with_capacity(disc_count);
    for _ in 0..disc_count {
        discs.push(parse_disc(reader)?);
    }
    Ok(GameState {
        discs,
        goal_tick_counter: reader.i32()?,
        state: reader.i32()?,
        red_score: reader.i32()?,
        blue_score: reader.i32()?,
        time_elapsed: reader.f64()?,
        pause_game_tick_counter: reader.i32()?,
        goal_conceding_team: reader.u8()?,
    })
}

fn parse_players(reader: &mut Reader<'_>) -> Result<Vec<ReplayPlayer>, ProtoError> {
    let count = reader.u8()? as usize;
    let mut players = Vec::with_capacity(count);
    for _ in 0..count {
        players.push(ReplayPlayer {
            is_admin: reader.u8()? != 0,
            avatar_number: reader.i32()?,
            avatar: reader.nullable_string()?,
            headless_avatar: reader.nullable_string()?,
            sync: reader.u8()? != 0,
            flag: reader.nullable_string()?,
            metadata: reader.i32()?,
            name: reader.nullable_string()?,
            input: reader.i32()?,
            id: reader.varint()? as u32,
            is_kicking: reader.u8()? != 0,
            kick_rate_max_tick_counter: reader.i16()?,
            kick_rate_min_tick_counter: reader.u8()?,
            team: team_from_id(reader.u8()?),
            disc_index: reader.i16()?,
        });
    }
    Ok(players)
}

fn parse_team_colors(reader: &mut Reader<'_>) -> Result<TeamColors, ProtoError> {
    let angle = reader.u8()?;
    let text = reader.i32()?;
    let count = reader.u8()? as usize;
    if count > 3 {
        return Err(ProtoError::InvalidPayload(
            "kit has more than three stripes".into(),
        ));
    }
    let mut colors = Vec::with_capacity(count);
    for _ in 0..count {
        colors.push(reader.i32()?);
    }
    Ok(TeamColors {
        angle,
        text,
        colors,
    })
}

fn parse_disc(reader: &mut Reader<'_>) -> Result<DiscState, ProtoError> {
    Ok(DiscState {
        pos: parse_point(reader)?,
        speed: parse_point(reader)?,
        gravity: parse_point(reader)?,
        radius: reader.f64()?,
        b_coef: reader.f64()?,
        inv_mass: reader.f64()?,
        damping: reader.f64()?,
        color: Rgba::from_wire(reader.i32()?),
        c_mask: CollisionFlag(reader.i32()? as u32),
        c_group: CollisionFlag(reader.i32()? as u32),
    })
}

fn parse_player_physics(reader: &mut Reader<'_>) -> Result<PlayerPhysics, ProtoError> {
    let b_coef = reader.f64()?;
    let inv_mass = reader.f64()?;
    let damping = reader.f64()?;
    let acceleration = reader.f64()?;
    let kicking_acceleration = reader.f64()?;
    let kicking_damping = reader.f64()?;
    let kick_strength = reader.f64()?;
    let gravity = parse_point(reader)?;
    let c_group = CollisionFlag(reader.i32()? as u32);
    let radius = reader.f64()?;
    let kickback = reader.f64()?;
    Ok(PlayerPhysics {
        b_coef,
        inv_mass,
        damping,
        acceleration,
        kicking_acceleration,
        kicking_damping,
        kick_strength,
        gravity,
        radius,
        kickback,
        c_group,
    })
}

pub(crate) fn parse_stadium(reader: &mut Reader<'_>) -> Result<Stadium, ProtoError> {
    let default_stadium_id = reader.u8()?;
    if default_stadium_id != 255 {
        return Stadium::builtin(default_stadium_id)
            .map_err(|e| ProtoError::InvalidPayload(e.to_string()));
    }

    let name = reader.nullable_string()?.unwrap_or_default();
    let bg_type = reader.i32()?;
    let background = Background {
        kind: match bg_type {
            1 => BackgroundKind::Grass,
            2 => BackgroundKind::Hockey,
            _ => BackgroundKind::None,
        },
        width: reader.f64()?,
        height: reader.f64()?,
        kick_off_radius: reader.f64()?,
        corner_radius: reader.f64()?,
        goal_line: reader.f64()?,
        color: Rgba::from_wire(reader.i32()?),
    };
    let width = reader.f64()?;
    let height = reader.f64()?;
    let spawn_distance = reader.f64()?;
    let player_physics = parse_player_physics(reader)?;
    let max_view_width = reader.u16()? as f64;
    let camera_follow = if reader.u8()? == 1 {
        CameraFollow::Player
    } else {
        CameraFollow::Ball
    };
    let can_be_stored = reader.u8()? != 0;
    let kickoff_reset = if reader.u8()? != 0 {
        KickoffReset::Full
    } else {
        KickoffReset::Partial
    };

    let vertex_count = reader.u8()? as usize;
    let mut vertexes = Vec::with_capacity(vertex_count);
    for _ in 0..vertex_count {
        vertexes.push(Vertex {
            position: parse_point(reader)?,
            b_coef: reader.f64()?,
            c_mask: CollisionFlag(reader.i32()? as u32),
            c_group: CollisionFlag(reader.i32()? as u32),
        });
    }

    let segment_count = reader.u8()? as usize;
    let mut segments = Vec::with_capacity(segment_count);
    for _ in 0..segment_count {
        let flags = reader.u8()?;
        let v0 = reader.u8()? as usize;
        let v1 = reader.u8()? as usize;
        let bias = if flags & 1 != 0 { reader.f64()? } else { 0.0 };
        let curve_f = if flags & 2 != 0 {
            reader.f64()?
        } else {
            f64::INFINITY
        };
        let color = if flags & 4 != 0 {
            Rgba::from_wire(reader.i32()?)
        } else {
            Rgba::BLACK
        };
        let vis = flags & 8 != 0;
        let b_coef = reader.f64()?;
        let c_mask = CollisionFlag(reader.i32()? as u32);
        let c_group = CollisionFlag(reader.i32()? as u32);
        if v0 >= vertexes.len() || v1 >= vertexes.len() {
            return Err(ProtoError::InvalidPayload(format!(
                "segment references vertex {v0}..{v1} of {}",
                vertexes.len()
            )));
        }
        let kickoff_barrier =
            c_group.intersects(CollisionFlag::RED_KO) || c_group.intersects(CollisionFlag::BLUE_KO);
        let shape = segment_shape(vertexes[v0].position, vertexes[v1].position, curve_f);
        let lines =
            tessellate_segment(&shape, b_coef, c_group, c_mask, vis, color, kickoff_barrier);
        segments.push(Segment {
            v0,
            v1,
            curve_f,
            bias,
            shape,
            b_coef,
            c_group,
            c_mask,
            vis,
            color,
            kickoff_barrier,
            lines,
        });
    }

    let plane_count = reader.u8()? as usize;
    let mut planes = Vec::with_capacity(plane_count);
    for _ in 0..plane_count {
        planes.push(Plane {
            normal: parse_point(reader)?,
            dist: reader.f64()?,
            b_coef: reader.f64()?,
            c_mask: CollisionFlag(reader.i32()? as u32),
            c_group: CollisionFlag(reader.i32()? as u32),
        });
    }

    let goal_count = reader.u8()? as usize;
    let mut goals = Vec::with_capacity(goal_count);
    for _ in 0..goal_count {
        goals.push(Goal {
            p0: parse_point(reader)?,
            p1: parse_point(reader)?,
            team: team_from_id(reader.u8()?),
        });
    }

    let disc_count = reader.u8()? as usize;
    let mut discs = Vec::with_capacity(disc_count);
    for _ in 0..disc_count {
        discs.push(parse_disc_def(reader)?);
    }

    let joint_count = reader.u8()? as usize;
    let mut joints = Vec::with_capacity(joint_count);
    for _ in 0..joint_count {
        let disc0 = reader.u8()? as usize;
        let disc1 = reader.u8()? as usize;
        let min_length = reader.f64()?;
        let max_length = reader.f64()?;
        let strength = reader.f64()?;
        let color = Rgba::from_wire(reader.i32()?);
        joints.push(Joint {
            disc0,
            disc1,
            min_length,
            max_length,
            strength,
            color,
        });
    }

    let red_spawn_points = parse_points(reader)?;
    let blue_spawn_points = parse_points(reader)?;

    let mut discs = discs;
    let ball_physics = if discs.is_empty() {
        return Err(ProtoError::InvalidPayload(
            "binary stadium has no ball disc".into(),
        ));
    } else {
        discs.remove(0)
    };

    Ok(Stadium {
        builtin_id: None,
        name,
        width,
        height,
        camera_width: width,
        camera_height: height,
        max_view_width,
        camera_follow,
        spawn_distance,
        can_be_stored,
        kickoff_reset,
        background,
        vertexes,
        segments,
        goals,
        discs,
        planes,
        joints,
        red_spawn_points,
        blue_spawn_points,
        player_physics,
        ball_physics,
        visual_ball_disc: 0,
    })
}

fn parse_disc_def(reader: &mut Reader<'_>) -> Result<DiscDef, ProtoError> {
    Ok(DiscDef {
        pos: parse_point(reader)?,
        speed: parse_point(reader)?,
        gravity: parse_point(reader)?,
        radius: reader.f64()?,
        b_coef: reader.f64()?,
        inv_mass: reader.f64()?,
        damping: reader.f64()?,
        color: Rgba::from_wire(reader.i32()?),
        c_mask: CollisionFlag(reader.i32()? as u32),
        c_group: CollisionFlag(reader.i32()? as u32),
    })
}

fn parse_points(reader: &mut Reader<'_>) -> Result<Vec<Vec2>, ProtoError> {
    let count = reader.u8()? as usize;
    let mut points = Vec::with_capacity(count);
    for _ in 0..count {
        points.push(parse_point(reader)?);
    }
    Ok(points)
}

fn parse_point(reader: &mut Reader<'_>) -> Result<Vec2, ProtoError> {
    Ok(Vec2::new(reader.f64()?, reader.f64()?))
}

pub fn encode_room_state(room: &RoomState) -> Vec<u8> {
    let mut writer = Writer::new(false);
    write_room_state(&mut writer, room);
    writer.into_bytes()
}

pub fn write_room_state(writer: &mut Writer, room: &RoomState) {
    writer.nullable_string(room.name.as_deref());
    writer.u8(room.teams_locked as u8);
    writer.i32(room.score_limit);
    writer.i32(room.time_limit);
    writer.i16(room.kick_rate_max);
    writer.u8(room.kick_rate_rate);
    writer.u8(room.kick_rate_min);
    writer.bytes(&encode_stadium(&room.stadium));

    match &room.game_state {
        Some(state) => {
            writer.u8(1);
            write_game_state(writer, state);
        }
        None => {
            writer.u8(0);
        }
    }

    writer.u8(room.players.len() as u8);
    for player in &room.players {
        write_player(writer, player);
    }
    write_team_colors(writer, &room.red_team_colors);
    write_team_colors(writer, &room.blue_team_colors);
}

fn write_game_state(writer: &mut Writer, state: &GameState) {
    writer.u8(state.discs.len() as u8);
    for disc in &state.discs {
        write_disc_state(writer, disc);
    }
    writer
        .i32(state.goal_tick_counter)
        .i32(state.state)
        .i32(state.red_score)
        .i32(state.blue_score)
        .f64(state.time_elapsed)
        .i32(state.pause_game_tick_counter)
        .u8(state.goal_conceding_team);
}

fn write_disc_state(writer: &mut Writer, disc: &DiscState) {
    write_point(writer, disc.pos);
    write_point(writer, disc.speed);
    write_point(writer, disc.gravity);
    writer
        .f64(disc.radius)
        .f64(disc.b_coef)
        .f64(disc.inv_mass)
        .f64(disc.damping)
        .i32(disc.color.to_wire())
        .i32(disc.c_mask.0 as i32)
        .i32(disc.c_group.0 as i32);
}

fn write_player(writer: &mut Writer, player: &ReplayPlayer) {
    writer.u8(player.is_admin as u8);
    writer.i32(player.avatar_number);
    writer.nullable_string(player.avatar.as_deref());
    writer.nullable_string(player.headless_avatar.as_deref());
    writer.u8(player.sync as u8);
    writer.nullable_string(player.flag.as_deref());
    writer.i32(player.metadata);
    writer.nullable_string(player.name.as_deref());
    writer.i32(player.input);
    writer.varint(player.id as u64);
    writer.u8(player.is_kicking as u8);
    writer.i16(player.kick_rate_max_tick_counter);
    writer.u8(player.kick_rate_min_tick_counter);
    write_team(writer, player.team);
    writer.i16(player.disc_index);
}

fn write_team_colors(writer: &mut Writer, colors: &TeamColors) {
    writer.u8(colors.angle);
    writer.i32(colors.text);
    writer.u8(colors.colors.len() as u8);
    for color in &colors.colors {
        writer.i32(*color);
    }
}

pub(crate) fn team_from_id(id: u8) -> Team {
    match id {
        1 => Team::Red,
        2 => Team::Blue,
        _ => Team::Spectator,
    }
}

fn write_team(writer: &mut Writer, team: Team) {
    writer.u8(match team {
        Team::Red => 1,
        Team::Blue => 2,
        Team::Spectator => 0,
    });
}

fn write_point(writer: &mut Writer, point: Vec2) {
    writer.f64(point.x).f64(point.y);
}

fn write_player_physics(writer: &mut Writer, physics: &PlayerPhysics) {
    writer
        .f64(physics.b_coef)
        .f64(physics.inv_mass)
        .f64(physics.damping)
        .f64(physics.acceleration)
        .f64(physics.kicking_acceleration)
        .f64(physics.kicking_damping)
        .f64(physics.kick_strength);
    write_point(writer, physics.gravity);
    writer
        .i32(physics.c_group.0 as i32)
        .f64(physics.radius)
        .f64(physics.kickback);
}

fn write_disc(writer: &mut Writer, disc: &DiscDef) {
    write_point(writer, disc.pos);
    write_point(writer, disc.speed);
    write_point(writer, disc.gravity);
    writer
        .f64(disc.radius)
        .f64(disc.b_coef)
        .f64(disc.inv_mass)
        .f64(disc.damping)
        .i32(disc.color.to_wire())
        .i32(disc.c_mask.0 as i32)
        .i32(disc.c_group.0 as i32);
}

pub fn stadium_checksum(stadium: &Stadium) -> u32 {
    let mut h = 0_u32;
    for b in encode_stadium(stadium) {
        h = h.wrapping_add(u32::from(b));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

pub fn encode_stadium(stadium: &Stadium) -> Vec<u8> {
    let mut writer = Writer::new(false);
    if let Some(id) = stadium.builtin_id {
        return vec![id];
    }
    writer.u8(255);
    writer.nullable_string(Some(stadium.name.as_str()));

    let background = &stadium.background;
    writer.i32(match background.kind {
        BackgroundKind::None => 0,
        BackgroundKind::Grass => 1,
        BackgroundKind::Hockey => 2,
    });
    writer
        .f64(background.width)
        .f64(background.height)
        .f64(background.kick_off_radius)
        .f64(background.corner_radius)
        .f64(background.goal_line)
        .i32(background.color.to_wire());

    writer
        .f64(stadium.width)
        .f64(stadium.height)
        .f64(stadium.spawn_distance);
    write_player_physics(&mut writer, &stadium.player_physics);
    writer.u16(stadium.max_view_width as u16);
    writer.u8(match stadium.camera_follow {
        CameraFollow::Ball => 0,
        CameraFollow::Player => 1,
    });
    writer.u8(stadium.can_be_stored as u8);
    writer.u8(match stadium.kickoff_reset {
        KickoffReset::Partial => 0,
        KickoffReset::Full => 1,
    });

    writer.u8(stadium.vertexes.len() as u8);
    for vertex in &stadium.vertexes {
        write_point(&mut writer, vertex.position);
        writer
            .f64(vertex.b_coef)
            .i32(vertex.c_mask.0 as i32)
            .i32(vertex.c_group.0 as i32);
    }

    writer.u8(stadium.segments.len() as u8);
    for segment in &stadium.segments {
        let mut flags = 0u8;
        if segment.bias != 0.0 {
            flags |= 1;
        }
        if segment.curve_f != f64::INFINITY {
            flags |= 2;
        }
        if segment.color.to_wire() != 0 {
            flags |= 4;
        }
        if segment.vis {
            flags |= 8;
        }
        writer.u8(flags).u8(segment.v0 as u8).u8(segment.v1 as u8);
        if flags & 1 != 0 {
            writer.f64(segment.bias);
        }
        if flags & 2 != 0 {
            writer.f64(segment.curve_f);
        }
        if flags & 4 != 0 {
            writer.i32(segment.color.to_wire());
        }
        writer
            .f64(segment.b_coef)
            .i32(segment.c_mask.0 as i32)
            .i32(segment.c_group.0 as i32);
    }

    writer.u8(stadium.planes.len() as u8);
    for plane in &stadium.planes {
        write_point(&mut writer, plane.normal);
        writer
            .f64(plane.dist)
            .f64(plane.b_coef)
            .i32(plane.c_mask.0 as i32)
            .i32(plane.c_group.0 as i32);
    }

    writer.u8(stadium.goals.len() as u8);
    for goal in &stadium.goals {
        write_point(&mut writer, goal.p0);
        write_point(&mut writer, goal.p1);
        write_team(&mut writer, goal.team);
    }

    writer.u8((stadium.discs.len() + 1) as u8);
    write_disc(&mut writer, &stadium.ball_physics);
    for disc in &stadium.discs {
        write_disc(&mut writer, disc);
    }

    writer.u8(stadium.joints.len() as u8);
    for joint in &stadium.joints {
        writer
            .u8(joint.disc0 as u8)
            .u8(joint.disc1 as u8)
            .f64(joint.min_length)
            .f64(joint.max_length)
            .f64(joint.strength)
            .i32(joint.color.to_wire());
    }

    for points in [&stadium.red_spawn_points, &stadium.blue_spawn_points] {
        writer.u8(points.len() as u8);
        for point in points {
            write_point(&mut writer, *point);
        }
    }

    writer.into_bytes()
}

