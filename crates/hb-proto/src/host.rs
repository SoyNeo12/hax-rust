use crate::{
    encode_host_message, encode_room_state, simulation as sim, FrameRecord, FullState, HostMessage,
    LiveEvent, RoomState,
};
use hb_core::{Game, Team};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const MAX_ROOM_PLAYERS: usize = 40;

#[derive(Clone, Debug)]
pub struct HostPlayer {
    pub ping: u32,

    delay: DelayWindow,

    last_frame: u32,
}

#[derive(Clone, Debug)]
struct DelayWindow {
    samples: [f64; 15],
    index: usize,
    sum: f64,
}

impl Default for DelayWindow {
    fn default() -> Self {
        Self {
            samples: [0.0; 15],
            index: 0,
            sum: 0.0,
        }
    }
}

impl DelayWindow {
    fn push(&mut self, value: f64) {
        self.sum -= self.samples[self.index];
        self.samples[self.index] = value;
        self.sum += value;
        self.index = (self.index + 1) % self.samples.len();
    }

    fn average(&self) -> f64 {
        self.sum / self.samples.len() as f64
    }
}

#[derive(Clone, Debug)]
pub enum HostOut {
    Send {
        client_id: u32,
        channel: u8,
        data: Vec<u8>,
    },
    Broadcast {
        channel: u8,
        data: Vec<u8>,
    },
}

pub enum HostActivity {
    Action(FrameRecord),
    Effect(u32, hb_core::GameEvent),
}

pub struct HostSession {
    name: String,
    pub players: BTreeMap<u32, HostPlayer>,
    pub local_id: u32,
    pub frame: u32,
    pub tick: u32,
    pub lead: u32,
    pub match_started: bool,

    ec: u32,
    queue: Vec<FrameRecord>,
    next_player_id: u32,
    accumulator: f64,
    last_clock_frame: u32,
    last_hash_frame: u32,
    last_ping: Instant,

    pub listed: bool,
    pub password: Option<String>,
    pub country: String,
    pub coordinates: (f32, f32),
    pub max_players: usize,

    activity: Vec<HostActivity>,
}

impl HostSession {
    pub fn new(
        game: &mut Game,
        name: String,
        nickname: String,
        password: Option<String>,
        max_players: usize,
        listed: bool,
        country: String,
        avatar: Option<String>,
    ) -> Self {
        game.stop_match();
        game.score_limit = 3;
        game.time_limit_minutes = 3;
        game.add_player_with_id(0, nickname.clone(), Team::Spectator);
        game.player_mut(0).unwrap().avatar = avatar;
        game.player_mut(0).unwrap().country = Some(country.clone());
        let mut players = BTreeMap::new();
        players.insert(
            0,
            HostPlayer {
                ping: 0,
                delay: DelayWindow::default(),
                last_frame: 0,
            },
        );
        Self {
            name,
            players,
            local_id: 0,
            frame: 0,
            tick: 0,
            lead: 2,
            match_started: false,
            ec: 0,
            queue: Vec::new(),
            next_player_id: 1,
            accumulator: 0.0,
            last_clock_frame: 0,
            last_hash_frame: 0,
            last_ping: Instant::now(),

            listed,
            password,
            country,
            coordinates: (0., 0.),
            max_players,
            activity: Vec::new(),
        }
    }
    pub fn take_activity(&mut self) -> Vec<HostActivity> {
        std::mem::take(&mut self.activity)
    }

    pub fn frame_time(&self) -> f64 {
        f64::from(self.frame) + self.accumulator / hb_core::physics::DT + f64::from(self.lead)
    }

    pub fn wall_frame(&self, unadvanced_seconds: f64) -> u32 {
        self.frame.saturating_add(
            ((self.accumulator + unadvanced_seconds) / hb_core::physics::DT).floor() as u32,
        )
    }

    pub fn project(&self, scratch: &mut Game, handicap: u32, extrapolation: f64) {
        let ahead = self.frame_time() - f64::from(self.frame) + f64::from(handicap) + extrapolation;
        crate::timeline::project(
            scratch,
            self.frame,
            ahead,
            self.queue.iter(),
            std::iter::empty(),
        );
    }

    pub fn join_peer(
        &mut self,
        game: &mut Game,
        name: String,
        country: String,
        avatar: Option<String>,
    ) -> (u32, Vec<HostOut>) {
        let id = self.next_player_id;
        self.next_player_id += 1;
        self.players.insert(
            id,
            HostPlayer {
                ping: 0,
                delay: DelayWindow::default(),
                last_frame: 0,
            },
        );
        let outputs = self.schedule(
            game,
            LiveEvent::PlayerJoin {
                id: id as i32,
                name: Some(name),
                country: Some(country),
                flag: avatar,
            },
            0,
            self.frame,
            false,
        );
        (id, outputs)
    }

    pub fn leave_peer(&mut self, game: &mut Game, id: u32) -> Vec<HostOut> {
        if self.players.remove(&id).is_none() {
            return Vec::new();
        }
        self.schedule(
            game,
            LiveEvent::PlayerLeave {
                id: id as i32,
                reason: None,
                banned: false,
            },
            0,
            self.frame,
            false,
        )
    }

    pub fn apply_client_action(
        &mut self,
        game: &mut Game,
        actor: u32,
        frame: u32,
        action_id: u32,
        event: LiveEvent,
    ) -> Vec<HostOut> {
        if !sim::allows_event(game, actor, &event) {
            return Vec::new();
        }

        let min = self.frame;
        let max = self.frame.saturating_add(20);
        let mut target = frame.clamp(min, max);
        let expected = self.frame.saturating_add(self.lead);
        let delta = frame as i64 - expected as i64;
        let delayed = matches!(
            event,
            LiveEvent::PlayerInput { .. } | LiveEvent::Pause { .. }
        );
        if delayed {
            if delta < -(self.lead as i64) - 3 {

                target = expected;
            } else {
                let clamped = delta.max(-(self.lead as i64)).min(self.lead as i64) as f64;
                if let Some(player) = self.players.get_mut(&actor) {
                    player.delay.push(clamped);
                }
            }
            let average = self
                .players
                .get(&actor)
                .map(|player| player.delay.average())
                .unwrap_or(0.0);
            if target < expected && average < -0.85 {
                target = expected;
            }
            let last = self
                .players
                .get(&actor)
                .map(|player| player.last_frame)
                .unwrap_or(0);
            if target < last {
                target = last;
            }
            if let Some(player) = self.players.get_mut(&actor) {
                player.last_frame = target;
            }
        }
        self.schedule_tick(game, event, actor, target, false, action_id, false)
    }

    pub fn schedule(
        &mut self,
        game: &mut Game,
        event: LiveEvent,
        actor: u32,
        frame: u32,
        delay: bool,
    ) -> Vec<HostOut> {
        self.schedule_tick(game, event, actor, frame, delay, 0, true)
    }

    fn schedule_tick(
        &mut self,
        game: &mut Game,
        event: LiveEvent,
        actor: u32,
        frame: u32,
        delay: bool,
        tick: u32,
        send_clock: bool,
    ) -> Vec<HostOut> {
        if !sim::allows_event(game, actor, &event) {
            return Vec::new();
        }
        let target = if delay {
            frame.saturating_add(self.lead)
        } else {
            frame
        };
        let mut record = FrameRecord {
            frame: target,
            delta: 0,
            id: actor as u16,
            tick,
            event,
        };
        let mut out = Vec::new();
        if target == self.frame {

            record.delta = self.ec;
            self.ec += 1;
            self.apply_record(game, &record);
        } else {
            let index = crate::timeline::slot(self.queue.iter(), &mut record);
            self.queue.insert(index, record.clone());
        }

        out.push(self.broadcast_frame(&record));

        if send_clock && self.frame > self.last_clock_frame {
            out.push(self.clock());
        }
        out
    }

    fn apply_record(&mut self, game: &mut Game, record: &FrameRecord) {
        if !sim::allows_event(game, record.id.into(), &record.event) {
            return;
        }
        self.activity.push(HostActivity::Action(record.clone()));
        sim::apply_frame(game, record);
        self.match_started = game.is_running();
    }

    fn broadcast_frame(&self, record: &FrameRecord) -> HostOut {
        HostOut::Broadcast {
            channel: 1,
            data: encode_host_message(&HostMessage::Frame(record.clone())).unwrap_or_default(),
        }
    }

    fn clock(&mut self) -> HostOut {
        let data = encode_host_message(&HostMessage::Ping {
            frame: self.frame,
            tick: self.tick,
        })
        .unwrap_or_default();
        self.last_clock_frame = self.frame;
        HostOut::Broadcast { channel: 2, data }
    }

    pub fn advance(&mut self, game: &mut Game, dt: f64) -> Vec<HostOut> {
        self.accumulator += dt;
        let mut out = Vec::new();
        let mut steps = 0;
        while self.accumulator >= hb_core::physics::DT && steps < 8 {
            self.accumulator -= hb_core::physics::DT;
            steps += 1;
            out.extend(self.step(game));
        }
        out
    }

    fn step(&mut self, game: &mut Game) -> Vec<HostOut> {
        let mut out = Vec::new();
        while let Some(record) = self.queue.first() {
            if record.frame > self.frame {
                break;
            }
            let record = self.queue.remove(0);
            self.apply_record(game, &record);
            self.ec += 1;
        }
        if self.match_started {
            game.tick();
            self.match_started = game.is_running();
            self.activity.extend(
                game.drain_events()
                    .into_iter()
                    .map(|e| HostActivity::Effect(self.frame, e)),
            );
        }

        self.tick = self.tick.wrapping_add(self.ec);
        self.ec = 0;
        self.frame += 1;

        while self
            .queue
            .first()
            .is_some_and(|r| r.frame == self.frame && r.delta == self.ec)
        {
            let r = self.queue.remove(0);
            self.apply_record(game, &r);
            self.ec += 1;
        }

        if self.frame - self.last_clock_frame >= 7 {
            out.push(self.clock());
        }
        if self.frame - self.last_hash_frame >= 600 {
            self.last_hash_frame = self.frame;
            if self.players.len() > 1 {
                if self.last_clock_frame != self.frame {
                    out.push(self.clock());
                }
                out.push(self.hash_event(game));
            }
        }
        if self.last_ping.elapsed() >= Duration::from_secs(3) {
            self.last_ping = Instant::now();
            out.extend(self.ping_list(game));
        }
        out
    }

    fn hash_event(&mut self, game: &Game) -> HostOut {
        let hash = room_hash(&self.room_state(game));
        let record = FrameRecord {
            frame: self.frame,
            delta: self.ec,
            id: 0,
            tick: 0,
            event: LiveEvent::Raw { data: hash },
        };
        self.ec += 1;

        HostOut::Broadcast {
            channel: 0,
            data: encode_host_message(&HostMessage::Frame(record)).unwrap_or_default(),
        }
    }

    fn ping_list(&mut self, game: &mut Game) -> Vec<HostOut> {
        let values = game
            .players
            .iter()
            .map(|player| self.players.get(&player.id).map(|p| p.ping).unwrap_or(0))
            .collect();
        let event = LiveEvent::PingList { values };
        sim::apply_event(game, 0, &event);
        vec![HostOut::Broadcast {
            channel: 0,
            data: encode_host_message(&HostMessage::Event(event)).unwrap_or_default(),
        }]
    }

    pub fn full_state(&mut self, game: &Game, local_id: u32) -> Vec<u8> {
        let room = self.room_state(game);
        let frames = self.queue.clone();
        encode_host_message(&HostMessage::FullState(FullState {
            local_id: local_id.min(u16::MAX as u32) as u16,
            frame: self.frame,
            tick: self.tick,
            lead: self.ec,
            room,
            frames,
        }))
        .unwrap_or_default()
    }

    pub fn room_metadata(&self, game: &Game) -> Option<Vec<u8>> {
        if !self.listed {
            return None;
        }
        let mut w = crate::Writer::new(true);
        w.u16(9);
        w.short_string(&crate::text::display_prefix(&self.name, 40))
            .expect("40 UTF-16 units fit in 120 bytes");
        w.short_string(&crate::text::display_prefix(&self.country, 3))
            .expect("three UTF-16 units fit in 9 bytes");
        w.f32(self.coordinates.0)
            .f32(self.coordinates.1)
            .bool(self.password.is_some());
        w.u8(self.max_players.min(MAX_ROOM_PLAYERS) as u8).u8(game
            .players
            .len()
            .min(MAX_ROOM_PLAYERS)
            as u8);
        Some(w.into_bytes())
    }

    pub fn room_state(&self, game: &Game) -> RoomState {
        sim::room_from_game(game, Some(self.name.clone()))
    }
}

pub fn room_hash(room: &RoomState) -> Vec<u8> {
    let bytes = encode_room_state(room);
    let mut hash = 0u32;

    for chunk in bytes.chunks_exact(4) {
        let mut word = [0u8; 4];
        word.copy_from_slice(chunk);
        hash ^= u32::from_be_bytes(word);
    }
    hash.to_be_bytes().to_vec()
}

