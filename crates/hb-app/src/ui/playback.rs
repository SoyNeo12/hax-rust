use hb_core::{physics::DT, Game};
use hb_proto::{decode_live_room_state, encode_room_state, simulation, ReplayData};
use std::collections::BTreeMap;

const GAP: u32 = 150;
const MAX_CHECKPOINTS: usize = 1200;
const BYTE_BUDGET: usize = 8 * 1024 * 1024;
const SPEEDS: [f64; 5] = [0.5, 0.75, 1., 2., 3.];
struct Checkpoint {
    bytes: Vec<u8>,
    next: usize,
    indicators: Vec<(u32, bool, u32)>,
}
impl Checkpoint {
    fn size(&self) -> usize {
        self.bytes.capacity() + self.indicators.capacity() * std::mem::size_of::<(u32, bool, u32)>()
    }
}

use crate::content::sfx::Sfx;
pub(super) enum Effect {
    PlayerChat(String, String),
    Announcement {
        message: String,
        color: i32,
        style: u8,
        ln: u8,
    },
    Notice(String),
    Sound(Sfx),
}

fn announcement(e: &mut Vec<Effect>, g: &Game, r: &hb_proto::ReplayEvent) {
    use hb_proto::LiveEvent::*;
    let who = |id| g.player(id).map(|p| p.name.as_str());
    let actor = who(r.player_id.into());
    let by = || actor.map_or_else(String::new, |s| format!(" by {s}"));
    match &r.event {
        Chat {
            message,
            color,
            style,
            ln,
        } => e.push(Effect::Announcement {
            message: message.clone(),
            color: *color,
            style: *style,
            ln: *ln,
        }),
        PlayerChat { message } => {
            if let Some(name) = actor {
                e.push(Effect::PlayerChat(name.to_owned(), message.clone()));
            }
        }
        PlayerJoin { name, .. } => {
            e.push(Effect::Notice(format!(
                "{} has joined",
                name.as_deref().unwrap_or("")
            )));
            e.push(Effect::Sound(Sfx::Join));
        }
        PlayerLeave { id, reason, banned } => {
            if let Some(name) = who(*id as u32) {
                let text = match reason {
                    None => format!("{name} has left"),
                    Some(reason) => format!(
                        "{name} was {}{}{}",
                        if *banned { "banned" } else { "kicked" },
                        by(),
                        if reason.is_empty() {
                            String::new()
                        } else {
                            format!(" ({reason})")
                        }
                    ),
                };
                e.push(Effect::Notice(text));
                e.push(Effect::Sound(Sfx::Leave));
            }
        }
        GameStart => e.push(Effect::Notice(format!("Game started{}", by()))),
        GameStop if actor.is_some() => e.push(Effect::Notice(format!("Game stopped{}", by()))),
        Pause { paused: true } if !g.paused => {
            e.push(Effect::Notice(format!("Game paused{}", by())))
        }
        PlayerAdminChange { id, admin } => {
            if let Some(name) = who(*id as u32) {
                e.push(Effect::Notice(format!(
                    "{name}{}{}",
                    if *admin {
                        " was given admin rights"
                    } else {
                        "'s admin rights were taken away"
                    },
                    by()
                )));
            }
        }
        PlayerTeamChange { id, team } if g.is_running() => {
            if let Some(name) = who(*id as u32) {
                e.push(Effect::Notice(format!(
                    "{name} was moved to {}{}",
                    match team {
                        hb_core::Team::Red => "Red",
                        hb_core::Team::Blue => "Blue",
                        _ => "Spectators",
                    },
                    by()
                )));
            }
        }
        KickRate { min, rate, max } => e.push(Effect::Notice(format!(
            "Kick Rate Limit set to (min: {min}, rate: {rate}, burst: {max}){}",
            by()
        ))),
        _ => {}
    }
}
pub struct ReplayPlayback {
    pub replay: std::sync::Arc<ReplayData>,
    pub frame: u32,
    next_event: usize,
    pub paused: bool,
    pub speed: f64,
    resumed: Option<std::time::Instant>,
    accumulator: f64,
    snaps: BTreeMap<u32, Checkpoint>,
    snap_bytes: usize,
}
impl ReplayPlayback {
    pub(super) fn new(replay: ReplayData) -> Self {
        Self {
            replay: replay.into(),
            frame: 0,
            next_event: 0,
            paused: false,
            speed: 1.,
            resumed: None,
            accumulator: 0.,
            snaps: BTreeMap::new(),
            snap_bytes: 0,
        }
    }
    pub(super) fn change_speed(&mut self, direction: i32) {
        let index = SPEEDS.iter().position(|&s| s == self.speed).unwrap_or(2) as i32;
        self.speed =
            SPEEDS[(index + direction.signum()).clamp(0, SPEEDS.len() as i32 - 1) as usize];
    }
    fn step(&mut self, game: &mut Game, mut effects: Option<&mut Vec<Effect>>) {
        if self.frame < self.replay.total_frames {
            simulation::step_replay_with(
                game,
                &self.replay,
                self.frame,
                &mut self.next_event,
                |g, r| {
                    if let Some(sink) = effects.as_mut() {
                        if simulation::allows_event(g, r.player_id.into(), &r.event) {
                            announcement(sink, g, r);
                        }
                    }
                },
            );
            self.frame += 1;
            if let Some(e) = effects {
                for event in game.drain_events() {
                    match event {
                        hb_core::GameEvent::Kick { .. } => e.push(Effect::Sound(Sfx::Kick)),
                        hb_core::GameEvent::Goal { .. } => e.push(Effect::Sound(Sfx::Goal)),
                        hb_core::GameEvent::MatchEnd { team } => e.push(Effect::Notice(format!(
                            "{} team won the match",
                            if team == hb_core::Team::Red {
                                "Red"
                            } else {
                                "Blue"
                            }
                        ))),
                        _ => {}
                    }
                }
            }
            if self.frame % GAP == 0 && !self.snaps.contains_key(&self.frame) {
                self.checkpoint(game);
            }
        }
        if self.frame >= self.replay.total_frames {
            self.paused = true;
            self.accumulator = 0.;
        }
    }
    fn checkpoint(&mut self, g: &Game) {
        let room = simulation::room_from_game(g, self.replay.room.name.clone());
        let snap = Checkpoint {
            bytes: encode_room_state(&room),
            next: self.next_event,
            indicators: g
                .players
                .iter()
                .filter(|p| p.typing || p.ping != 0)
                .map(|p| (p.id, p.typing, p.ping))
                .collect(),
        };
        let size = snap.size();
        if size > BYTE_BUDGET {
            return;
        }
        while self.snaps.len() >= MAX_CHECKPOINTS || self.snap_bytes + size > BYTE_BUDGET {
            if let Some((_, old)) = self.snaps.pop_first() {
                self.snap_bytes -= old.size();
            } else {
                break;
            }
        }
        self.snap_bytes += size;
        self.snaps.insert(self.frame, snap);
    }
    pub(super) fn seek(&mut self, game: &mut Game, target: u32) {
        let target = target.min(self.replay.total_frames);
        let best = self.snaps.range(..=target).next_back();
        if target < self.frame || best.is_some_and(|(&f, _)| f > self.frame) {
            if let Some((f, s, room)) =
                best.and_then(|(&f, s)| Some((f, s, decode_live_room_state(&s.bytes).ok()?)))
            {
                *game = simulation::game_from_room(&room);
                self.frame = f;
                self.next_event = s.next;
                for &(id, typing, ping) in &s.indicators {
                    if let Some(p) = game.player_mut(id) {
                        p.typing = typing;
                        p.ping = ping;
                    }
                }
            } else {
                *game = simulation::game_from_room(&self.replay.room);
                self.frame = 0;
                self.next_event = 0;
            }
        }
        self.accumulator = 0.;
        while self.frame < target {
            self.step(game, None);
        }
        if target == self.replay.total_frames {
            self.paused = true;
        }
        game.drain_events();
    }

    pub(super) fn resume_wall_clock(&mut self) {
        self.resumed = Some(std::time::Instant::now());
    }
    pub(super) fn advance(&mut self, game: &mut Game, dt: f64) -> Vec<Effect> {
        let dt = self
            .resumed
            .take()
            .map_or(dt, |t| dt.min(t.elapsed().as_secs_f64()));
        let mut effects = Vec::new();
        if !self.paused {
            self.accumulator += dt * self.speed;

            for _ in 0..120 {
                if self.accumulator < DT || self.paused {
                    break;
                }
                self.accumulator -= DT;
                self.step(game, Some(&mut effects));
            }
        }
        effects
    }
    pub(super) fn fraction(&self) -> f64 {
        (self.accumulator / DT).clamp(0., 1.)
    }
}

