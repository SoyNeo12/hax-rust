use crate::{stadium::CameraFollow, Game, Vec2};

#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    pub origin: Vec2,
    pub size: Vec2,
    pub raster: (u32, u32),
    pub zoom: f64,
    pub center_y: f64,
    pub world_size: Vec2,
}

pub const GAME_RESOLUTIONS: [(u32, u32); 9] = [
    (1024, 576),
    (1024, 768),
    (1280, 720),
    (1280, 1024),
    (1440, 900),
    (1600, 900),
    (1920, 1080),
    (2560, 1080),
    (2880, 960),
];

impl Viewport {
    pub fn new(
        window: Vec2,
        device_pixel_ratio: f64,
        mode: usize,
        res_scale: usize,
        fixed: usize,
        max_width: f64,
        chat: f64,
    ) -> Self {
        let restricted = mode == 1;
        let top = 35.0;
        let bottom = chat.min((window.y - top - 1.0).max(0.0));
        let size = if restricted {
            Vec2::new(
                window.x.min(840.),
                (window.y - top - bottom).clamp(1., 410.),
            )
        } else {
            window
        };
        let origin = if restricted {
            Vec2::new(
                (window.x - size.x) / 2.,
                (window.y - bottom + top - size.y) / 2.,
            )
        } else {
            Vec2::ZERO
        };
        let scale = [1., 0.75, 0.5, 0.25][res_scale.min(3)];
        let density = device_pixel_ratio * scale;
        let raster = fixed
            .checked_sub(1)
            .and_then(|i| GAME_RESOLUTIONS.get(i))
            .copied()
            .unwrap_or_else(|| {
                (
                    (size.x * density).round().max(1.) as u32,
                    (size.y * density).round().max(1.) as u32,
                )
            });
        let (w, h) = (f64::from(raster.0), f64::from(raster.1));
        let mut zoom = if mode == 0 {
            h / 610.
        } else {
            density * (1. + 0.25 * mode.min(8).saturating_sub(2) as f64)
        };
        if max_width > 0. {
            zoom = zoom.max(w / max_width);
        }
        let (top, bottom) = if restricted {
            (0., 0.)
        } else {

            (top * scale, chat * density)
        };
        Self {
            origin,
            size,
            raster,
            zoom,
            center_y: (h + top - bottom) * 0.5,
            world_size: Vec2::new(w / zoom, (h - top - bottom) / zoom),
        }
    }
}

pub fn follow(
    center: &mut Vec2,
    game: &Game,
    local: Option<u32>,
    world: Vec2,
    dt: f64,
    smoothing: f64,
) {
    let local = local
        .and_then(|id| game.player(id))
        .and_then(|p| game.discs.get(p.disc))
        .map(|d| d.pos);
    let ball = game.discs.get(game.ball).map_or(Vec2::ZERO, |d| d.pos);
    let target = match local {
        None => ball,
        Some(p) if game.stadium.camera_follow == CameraFollow::Player => p,
        Some(p) => {
            let bound = |value, player, half| {
                let hi = player + half - 50.;
                let lo = player - half + 50.;
                if value > hi {
                    hi
                } else if value < lo {
                    lo
                } else {
                    value
                }
            };
            let mid = (ball + p) * 0.5;
            Vec2::new(
                bound(mid.x, p.x, world.x * 0.5),
                bound(mid.y, p.y, world.y * 0.5),
            )
        }
    };
    if target.is_finite() {
        *center = center.lerp(target, smoothing.clamp(0.01, 1.) * (dt * 60.).clamp(0., 1.));
    }
    let bounds = Vec2::new(game.stadium.width, game.stadium.height) - world * 0.5;
    center.x = center.x.clamp(-bounds.x.max(0.), bounds.x.max(0.));
    center.y = center.y.clamp(-bounds.y.max(0.), bounds.y.max(0.));
}

#[derive(Default)]
pub struct BallRoll {
    last: Option<Vec2>,
    angle: f64,
    heading: f64,
}
impl BallRoll {

    pub fn sample(&mut self, pos: Vec2, radius: f64, frames: u32) -> (u32, f32) {
        if let Some(last) = self.last.replace(pos) {
            let d = pos - last;
            let distance = d.length();
            let radius = radius.max(0.1);

            if distance > 1e-5 && distance <= radius * 8.0 {
                self.angle = (self.angle + distance / radius).rem_euclid(std::f64::consts::TAU);
                if distance >= radius * 0.015 {
                    self.heading = d.y.atan2(d.x);
                }
            }
        }
        let n = frames.max(1);
        (
            (self.angle / (std::f64::consts::TAU / f64::from(n))).round() as u32 % n,
            self.heading as f32,
        )
    }
}

