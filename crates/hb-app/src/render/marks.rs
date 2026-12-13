use super::{BackgroundKind, Camera, Game, Stadium, Vec2};
use macroquad::prelude::{
    draw_circle, draw_ellipse, draw_line, draw_rectangle, draw_texture_ex, vec2, Color,
    DrawTextureParams, ImageFormat, Texture2D, WHITE,
};
use std::sync::{Arc, Weak};

#[derive(Clone, Copy, PartialEq, Default)]
enum Style {
    #[default]
    None,
    Dirt,
    Ice,
    Sand,
}
impl Style {
    fn for_pitch(bg: BackgroundKind) -> Self {
        match crate::content::local_storage::get("pandaFieldBgPreset").as_deref() {
            Some("parquet") => Self::None,
            Some("ice") => Self::Ice,
            Some("sand") => Self::Sand,
            Some("grass-clean" | "clay") => Self::Dirt,
            _ => match bg {
                BackgroundKind::Grass => Self::Dirt,
                BackgroundKind::Hockey => Self::Ice,
                _ => Self::None,
            },
        }
    }
    fn texture(self) -> Texture2D {
        let bytes: &[u8] = match self {
            Self::Ice => include_bytes!("../../assets/field/stain-ice.png"),
            Self::Sand => include_bytes!("../../assets/field/stain-sand.png"),
            Self::Dirt => include_bytes!("../../assets/field/stain-dirt.png"),
            Self::None => unreachable!(),
        };
        Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png))
    }
    fn colors(self) -> [[u8; 4]; 4] {
        match self {
            Self::Ice => [
                [178, 206, 230, 77],
                [118, 154, 190, 36],
                [255, 255, 255, 61],
                [255, 255, 255, 26],
            ],
            Self::Sand => [
                [96, 78, 44, 97],
                [58, 44, 24, 66],
                [255, 244, 210, 36],
                [62, 48, 26, 31],
            ],
            _ => [
                [84, 50, 30, 92],
                [50, 28, 16, 77],
                [230, 190, 140, 31],
                [42, 24, 12, 36],
            ],
        }
    }
}
struct Mark {
    pos: Vec2,
    angle: f64,
    w: f64,
    l: f64,
    a: f64,
    age: u8,
}
#[derive(Default)]
pub(super) struct Marks {
    map: Weak<Stadium>,
    border: Vec<Vec2>,
    style: Style,
    ttl: f64,
    prev: Option<Vec2>,
    marks: Vec<Mark>,
    stains: Vec<((i32, i32), f32)>,
    sprite: Option<Texture2D>,
}
fn vary(p: Vec2, k: u8) -> f64 {
    let n = (p.x * 12.9898 + p.y * 78.233 + f64::from(k) * 12.53).sin() * 43758.5453;
    n - n.floor()
}

pub(super) fn border(map: &Stadium) -> Vec<Vec2> {
    let mut edges = vec![Vec::new(); map.vertexes.len()];
    for (i, s) in map
        .segments
        .iter()
        .enumerate()
        .filter(|(_, s)| s.c_group.0 & 32 != 0)
    {
        edges[s.v0].push(i);
        edges[s.v1].push(i);
    }
    let mut seen = vec![false; map.segments.len()];
    let mut best = Vec::new();
    let mut best_area = -1.;
    for (i, start) in map.segments.iter().enumerate() {
        if seen[i]
            || start.c_group.0 & 32 == 0
            || edges[start.v0].len() != 2
            || edges[start.v1].len() != 2
        {
            continue;
        }
        let (mut vertex, mut seg) = (start.v0, i);
        let mut poly = vec![map.vertexes[vertex].position];
        seen[i] = true;
        for _ in 0..=map.segments.len().min(8000) {
            let e = &edges[vertex];
            if e.len() != 2 {
                break;
            }
            let next = if e[0] == seg { e[1] } else { e[0] };
            if seen[next] && next != i {
                break;
            }
            let s = &map.segments[next];
            let other = if s.v0 == vertex { s.v1 } else { s.v0 };
            if edges[other].len() != 2 {
                break;
            }
            seen[next] = true;
            poly.push(map.vertexes[other].position);
            if other == start.v0 {
                let area = poly
                    .windows(2)
                    .map(|p| p[0].x * p[1].y - p[1].x * p[0].y)
                    .sum::<f64>()
                    .abs();
                if poly.len() > 2 && area > best_area {
                    best_area = area;
                    best = poly;
                }
                break;
            }
            vertex = other;
            seg = next;
        }
    }
    best
}
pub(super) fn inside_loop(poly: &[Vec2], p: Vec2) -> bool {
    poly.windows(2).fold(false, |inside, e| {
        let (a, b) = (e[0], e[1]);
        inside ^ ((a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x)
    })
}

impl Marks {
    fn contains(&self, p: Vec2, map: &Stadium) -> bool {
        if self.border.is_empty() {
            return p.x.abs() < map.background.width && p.y.abs() < map.background.height;
        }
        inside_loop(&self.border, p)
    }
    fn stamp(&mut self, p: Vec2, map: &Stadium) {
        let prev = self.prev.replace(p);
        let Some(prev) = prev else {
            return;
        };
        let delta = p - prev;
        let len = delta.length();
        if len < 0.5 || !self.contains(p, map) {
            return;
        }
        let x = (p.x / 14. + 0.5).floor() as i32;
        let y = (p.y / 14. + 0.5).floor() as i32;
        for (dx, dy) in [
            (0, 0),
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ] {
            let key = (x.saturating_add(dx), y.saturating_add(dy));
            let amount = if dx == 0 && dy == 0 { 0.13 } else { 0.03 };
            if let Some((_, v)) = self.stains.iter_mut().find(|(k, _)| *k == key) {
                *v = (*v + amount).min(1.);
            } else {
                if self.stains.len() >= 1300 {
                    self.stains.remove(0);
                }
                self.stains.push((key, amount));
            }
        }
        if vary(p, 1) < 0.2 {
            return;
        }
        if self.marks.len() == 340 {
            self.marks.remove(0);
        }
        self.marks.push(Mark {
            pos: p,
            angle: delta.y.atan2(delta.x),
            w: 3. + 2. * vary(p, 2),
            l: (len + 2. + 2.6 * vary(p, 3)).min(6.),
            a: match self.style {
                Style::Ice => 0.4,
                Style::Sand => 0.5,
                _ => 0.42,
            } * (0.75 + 0.35 * vary(p, 4)),
            age: 0,
        });
    }
    pub(super) fn draw(
        &mut self,
        cam: &Camera,
        w: f32,
        h: f32,
        game: &Game,
        local: Option<u32>,
        dt: f64,
    ) {
        let changed = !Weak::ptr_eq(&self.map, &Arc::downgrade(&game.stadium));
        self.ttl -= dt.max(0.);
        if changed || self.ttl <= 0. {
            self.ttl = 0.25;
            let style = Style::for_pitch(game.stadium.background.kind);
            if changed || self.style != style {
                self.map = Arc::downgrade(&game.stadium);
                self.style = style;
                self.prev = None;
                self.marks.clear();
                self.stains.clear();
                self.sprite = None;
                self.border = if style != Style::None && local.is_some() {
                    border(&game.stadium)
                } else {
                    vec![]
                };
            }
        }
        if self.style == Style::None {
            return;
        }
        let z = cam.zoom as f32;
        self.stains.retain_mut(|(_, v)| {
            *v *= 0.93;
            *v >= 0.04
        });
        if !self.stains.is_empty() {
            let style = self.style;
            let tex = self.sprite.get_or_insert_with(|| style.texture());
            let size = 12.6 * z;
            for &((x, y), v) in &self.stains {
                let (px, py) =
                    cam.to_screen(Vec2::new(f64::from(x) * 14., f64::from(y) * 14.), w, h);
                draw_texture_ex(
                    tex,
                    px - size / 2.,
                    py - size / 2.,
                    Color {
                        a: v.min(0.6),
                        ..WHITE
                    },
                    DrawTextureParams {
                        dest_size: Some(vec2(size, size)),
                        ..Default::default()
                    },
                );
            }
        }
        self.marks.retain_mut(|m| {
            m.age += 1;
            m.age < 26
        });
        let colors = self.style.colors();
        for m in &self.marks {
            let (cx, cy) = cam.to_screen(m.pos, w, h);
            let alpha = m.a * (1. - f64::from(m.age) / 26.);
            let cols = colors.map(|[r, g, b, a]| {
                Color::from_rgba(
                    r,
                    g,
                    b,
                    (alpha * f64::from(a) * if self.style == Style::Ice { 0.7 } else { 1. }) as u8,
                )
            });
            let [main, sh, hi, grain] = cols;
            let (s, c) = m.angle.sin_cos();
            let pt = |x: f64, y: f64| {
                (
                    cx + ((c * x - s * y) as f32) * z,
                    cy + ((s * x + c * y) as f32) * z,
                )
            };
            let line = |x1, y1, x2, y2, thick: f32, col| {
                let a = pt(x1, y1);
                let b = pt(x2, y2);
                draw_line(a.0, a.1, b.0, b.1, thick * z, col)
            };
            if self.style == Style::Ice {
                for k in [0., 1., 2.] {
                    let oy = vary(m.pos + Vec2::new(k * 1.7, k * 9.1), 6) * 3. - 1.5;
                    line(
                        -m.l * 1.15,
                        oy,
                        m.l * 1.05,
                        oy + vary(m.pos + Vec2::new(k * 3.3, 0.), 7) * 2.4 - 1.2,
                        2.,
                        main,
                    );
                    line(-m.l * 0.7, oy - 1.2, m.l * 0.7, oy - 0.6, 1., grain);
                }
                draw_circle(cx, cy, (m.w * 0.7) as f32 * z, hi);
            } else {
                let off = pt(-m.l * 0.18, 0.);
                let rot = m.angle.to_degrees() as f32;
                draw_ellipse(
                    off.0,
                    off.1,
                    (m.l * 0.7) as f32 * z,
                    (m.w * 0.96) as f32 * z,
                    rot,
                    sh,
                );
                draw_ellipse(
                    cx,
                    cy,
                    m.l as f32 * z,
                    (if self.style == Style::Sand {
                        1.2 * m.w
                    } else {
                        m.w
                    }) as f32
                        * z,
                    rot,
                    main,
                );
                for k in [0., 1., 2.] {
                    let oy = (k - 1.) * m.w * 0.5;
                    line(
                        m.l * 0.3,
                        oy,
                        m.l * 0.95,
                        oy + vary(m.pos + Vec2::new(k * 3.1, k * 7.7), 5) * 2. - 1.,
                        1.5,
                        grain,
                    );
                }
                let (x, y) = pt(m.l * 0.5, m.w * 0.12);
                draw_circle(x, y, z, hi);
                if self.style == Style::Sand {
                    for k in [0., 1., 2., 3., 4.] {
                        let rr = vary(m.pos + Vec2::new(k * 5.7, k * 3.9), 8);
                        let (x, y) = pt(rr * m.w - m.w * 0.4, -m.w * 0.5 + rr * m.w);
                        draw_rectangle(x, y, z, z, grain);
                    }
                }
            }
        }
        if let Some(disc) = local
            .and_then(|id| game.player(id))
            .filter(|p| p.input.kick)
            .and_then(|p| game.discs.get(p.disc))
        {
            self.stamp(disc.pos, &game.stadium);
        } else {
            self.prev = None;
        }
    }
}

