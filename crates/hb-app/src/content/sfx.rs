use hb_core::{physics::MatchState, Game, Team, Vec2};
use maudio::{
    data_source::sources::decoder::{Borrowed, Decoder, DecoderBuilder},
    engine::Engine,
    sound::Sound,
};
use std::cell::OnceCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Chat,
    Highlight,
    Kick,
    Goal,
    Join,
    Leave,
    Crowd,
}
impl Sfx {
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Chat => include_bytes!("../../assets/sounds/chat.wav"),
            Self::Highlight => include_bytes!("../../assets/sounds/highlight.wav"),
            Self::Kick => include_bytes!("../../assets/sounds/kick.wav"),
            Self::Goal => include_bytes!("../../assets/sounds/goal.wav"),
            Self::Join => include_bytes!("../../assets/sounds/join.wav"),
            Self::Leave => include_bytes!("../../assets/sounds/leave.wav"),
            Self::Crowd => include_bytes!("../../assets/sounds/crowd.ogg"),
        }
    }
}
struct Voice {

    sound: Sound,
    _decoder: Decoder<f32, Borrowed<'static>>,
}
impl Voice {
    fn start(engine: &Engine, sfx: Sfx, gain: f32) -> maudio::MaResult<Self> {
        let decoder = DecoderBuilder::new_f32().from_memory(sfx.bytes())?;
        let sound = engine.new_sound_from_source(&decoder)?;
        sound.set_volume(gain);
        sound.set_looping(sfx == Sfx::Crowd);
        sound.play_sound()?;
        Ok(Self {
            sound,
            _decoder: decoder,
        })
    }
}

fn crowd_target(game: &Game) -> Option<f64> {
    if game.pause_ticks() > 0 {
        return None;
    }
    if game.match_state == MatchState::GoalPause {
        return Some(1.);
    }
    if game.match_state != MatchState::Playing {
        return None;
    }
    let ball = game.discs.get(game.ball)?.pos;
    let mut red = None;
    let mut blue = None;
    for p in &game.players {
        let side: &mut Option<(f64, f64, Vec2)> = match p.team {
            Team::Red => &mut red,
            Team::Blue => &mut blue,
            _ => continue,
        };
        let Some(d) = game.discs.get(p.disc) else {
            continue;
        };
        let offset = d.pos - ball;
        let dist = offset.dot(offset);
        let (right, best, closest) = side.get_or_insert((d.pos.x, dist, d.pos));
        *right = right.max(d.pos.x);
        if dist < *best {
            *best = dist;
            *closest = d.pos;
        }
    }
    let (red_line, _, attacker) = red?;
    let (blue_line, _, defender) = blue?;
    ((ball.x > 20. && ball.x > blue_line && attacker.x > blue_line)
        || (ball.x < -20. && ball.x < red_line && defender.x < red_line))
        .then_some(0.3)
}

#[derive(Default)]
struct Crowd {
    gain: f64,
    target: f64,
    hold_ms: f64,
    carry_ms: f64,
}
impl Crowd {
    fn advance(&mut self, dt: f64, requested: Option<f64>) -> f32 {
        if self.target > 0. || self.gain > 0. {
            self.carry_ms += dt.max(0.) * 1000.;
            while self.carry_ms >= 17. {
                self.carry_ms -= 17.;
                self.gain += (self.target - self.gain) * 0.025;
                self.hold_ms -= 17.;
                if self.hold_ms <= 0. {
                    self.target = 0.;
                }
                if self.target <= 0. && self.gain < 0.05 {
                    *self = Self::default();
                    break;
                }
            }
        }
        if let Some(target) = requested {
            self.hold_ms = 1000. / 6.;
            self.target = target;
        }
        self.gain as f32
    }
}

pub struct SfxPlayer {
    voices: Vec<Voice>,
    ambience: Option<Voice>,
    crowd: Crowd,
    volume: f32,

    engine: OnceCell<Option<Engine>>,
}
impl SfxPlayer {
    pub fn new() -> Self {
        Self {
            voices: Vec::new(),
            ambience: None,
            crowd: Default::default(),
            volume: 1.,
            engine: OnceCell::new(),
        }
    }
    fn engine(&self) -> Option<&Engine> {
        self.engine
            .get_or_init(|| {
                let engine = Engine::new().ok()?;
                let _ = engine.set_volume(self.volume);
                Some(engine)
            })
            .as_ref()
    }
    pub fn set_volume(&mut self, v: f32) {
        let v = v.clamp(0., 1.);
        if self.volume != v {
            self.volume = v;
            if let Some(Some(engine)) = self.engine.get() {
                let _ = engine.set_volume(v);
            }
        }
    }
    pub fn play(&mut self, effect: Sfx) {
        if self.volume <= 0. {
            return;
        }
        self.voices.retain(|v| v.sound.is_playing());
        if let Some(v) = self.engine().and_then(|e| Voice::start(e, effect, 1.).ok()) {
            self.voices.push(v);
        }
    }
    pub fn update(&mut self, game: Option<&Game>, enabled: bool, dt: f64) {
        self.voices.retain(|v| v.sound.is_playing());
        let gain = self.crowd.advance(dt, game.and_then(crowd_target));
        if gain <= 0. || !enabled || self.volume <= 0. {
            self.ambience = None;
        } else if let Some(voice) = &self.ambience {
            voice.sound.set_volume(gain);
        } else {
            self.ambience = self
                .engine()
                .and_then(|e| Voice::start(e, Sfx::Crowd, gain).ok());
        }
    }
}
impl Default for SfxPlayer {
    fn default() -> Self {
        Self::new()
    }
}

