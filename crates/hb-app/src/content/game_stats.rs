use super::profiles::PandaStats;
use hb_core::{Team, Vec2};
use std::collections::VecDeque;

struct Touch {
    id: u32,
    team: Team,
    time: f64,
}
#[derive(Default)]
pub struct Observations {
    touches: VecDeque<Touch>,
    owner: Option<u32>,
    last_sample: Option<(f64, Vec2)>,
    speed: f64,
    max_speed: f64,
    peak: f64,
    window: Option<f64>,
    last_end: Option<f64>,
    possession_fraction: f64,
}
impl Observations {

    pub fn kick(&mut self, s: &mut PandaStats, now: f64, local: u32, id: u32, team: Team) -> bool {
        if team == Team::Spectator {
            return false;
        }
        while self.touches.front().is_some_and(|t| now - t.time > 30000.) {
            self.touches.pop_front();
        }
        if self
            .touches
            .iter()
            .rev()
            .take_while(|t| now - t.time < 250.)
            .any(|t| t.id == id)
        {
            return false;
        }
        let previous = self.touches.back().map(|t| t.team);
        self.touches.push_back(Touch {
            id,
            team,
            time: now,
        });
        self.owner = Some(id);
        if id != local {
            return false;
        }
        if self.window.is_some() {
            self.flush(s);
        }
        s.tc += 1;
        if previous.is_some_and(|t| t != team) {
            s.cl += 1;
        }
        self.peak = self.speed;
        self.window = Some(now + 260.);
        true
    }
    fn flush(&mut self, s: &mut PandaStats) {
        if self.max_speed > 0.15 && self.peak >= self.max_speed * 0.5 {
            s.sh += 1;
            s.bm = s.bm.max((self.peak * 1000.).round() as i64);
        }
        self.max_speed = self.max_speed.max(self.peak);
        self.window = None;
        self.peak = 0.;
    }

    pub fn sample(&mut self, s: &mut PandaStats, now: f64, id: u32, pos: Vec2) -> bool {
        let pos = Vec2::new(pos.x.trunc(), pos.y.trunc());
        if let Some((t, p)) = self.last_sample.replace((now, pos)) {
            let dt = now - t;
            if dt > 0. && dt < 500. {
                self.speed = (pos - p).length() / dt;
                self.max_speed = self.max_speed.max(self.speed);
                if self.window.is_some() {
                    self.peak = self.peak.max(self.speed);
                }
                if self.owner == Some(id) {
                    self.possession_fraction += dt;
                    s.ps += self.possession_fraction as i64;
                    self.possession_fraction = self.possession_fraction.fract();
                }
            }
        }
        if self.window.is_some_and(|t| now >= t) {
            self.flush(s);
            true
        } else {
            false
        }
    }
    pub fn goal(&self, s: &mut PandaStats, now: f64, local: u32, team: Team, scored: Team) -> bool {
        let Some(last) = self.touches.back().filter(|t| now - t.time <= 12000.) else {
            return false;
        };
        if team == Team::Spectator {
            return false;
        }
        if last.id == local {
            if scored == team {
                s.g += 1;
            } else {
                s.og += 1;
            }
        } else if scored == team && last.team == team {
            if self
                .touches
                .iter()
                .rev()
                .filter(|t| t.time < last.time)
                .take_while(|t| t.team == team && last.time - t.time <= 10000.)
                .any(|t| t.id == local)
            {
                s.a += 1;
            }
        }
        true
    }
    pub fn end(&mut self, s: &mut PandaStats, now: f64, team: Team, winner: Team) -> bool {
        if self.last_end.is_some_and(|t| now - t < 1500.) {
            return false;
        }
        self.last_end = Some(now);
        if team == Team::Spectator {
            return false;
        }
        if winner == team {
            s.w += 1;
        } else if winner == Team::Spectator {
            s.d += 1;
        } else {
            s.l += 1;
        }
        s.m += 1;
        s.bn += 1;
        *self = Self {
            last_end: Some(now),
            ..Default::default()
        };
        true
    }
}

