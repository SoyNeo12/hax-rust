use super::{Camera, Game, Stadium, Vec2};
use hb_core::goal_net::{GoalNet, NetBall};
use macroquad::prelude::{
    draw_mesh, draw_texture_ex, vec2, Color, DrawTextureParams, Mesh, Texture2D, Vertex, WHITE,
};
use std::{
    fmt::Write,
    sync::{Arc, Weak},
};

#[derive(Default)]
pub(super) struct Nets {
    map: Weak<Stadium>,
    mode: usize,
    items: Vec<NetView>,
    hidden: Vec<bool>,
    prev: Option<Vec2>,
    acc_ms: f64,
}
struct NetView {
    net: GoalNet,
    front: Strips,
    shadow: Strips,
    sprites: Option<Sprites>,
    dirty: bool,
    scratch: Vec<Vec2>,
    bounds: (Vec2, Vec2),
}
struct Sprites {
    scale: u8,
    origin: Vec2,
    size: Vec2,
    shadow: Texture2D,
    frame: Texture2D,
}

fn render_bounds(n: &GoalNet) -> (Vec2, Vec2) {
    let (a, b) = n.mouth();
    let (mut lo, mut hi) = (a, a);
    for p in n.contour.iter().copied().chain([b]) {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let m = n.depth * 0.4 + roof_lift(n, 2).length() + n.post + 32.;
    (lo - Vec2::new(m, m), hi + Vec2::new(m, m))
}
impl Nets {
    pub(super) fn hidden(&self, index: usize) -> bool {
        self.hidden.get(index) == Some(&true)
    }
    pub(super) fn prepare(&mut self, game: &Game, mode: usize, dt: f64) {
        let key = Arc::downgrade(&game.stadium);
        let changed = !Weak::ptr_eq(&key, &self.map) || mode != self.mode;
        if changed {
            *self = Self {
                map: key,
                mode,
                ..Self::default()
            };
            if mode != 0 {
                let mut budget = 8192;
                if mode == 2 {
                    self.hidden.resize(game.stadium.segments.len(), false);
                }
                for goal in &game.stadium.goals {
                    if let Some(net) = GoalNet::build(&game.stadium, goal) {
                        if net.nodes.len() > budget {
                            continue;
                        }
                        budget -= net.nodes.len();
                        if mode == 2 {
                            for &s in &net.segments {
                                self.hidden[s] = true;
                            }
                        }
                        self.items.push(NetView {
                            bounds: render_bounds(&net),
                            net,
                            front: Strips::default(),
                            shadow: Strips::default(),
                            sprites: None,
                            dirty: true,
                            scratch: Vec::new(),
                        });
                    }
                    if budget < 12 {
                        break;
                    }
                }
            }
        }
        if self.items.is_empty() {
            return;
        }
        let ball = game.discs.get(game.ball).map(|d| {
            let mut delta = self.prev.map_or(Vec2::ZERO, |p| d.pos - p);
            if delta.x.abs() > 45. || delta.y.abs() > 45. {
                delta = Vec2::ZERO;
            }
            NetBall {
                pos: d.pos,
                delta,
                radius: d.radius,
            }
        });
        self.prev = ball.map(|b| b.pos);
        if !changed {
            self.acc_ms += (dt * 1000.).clamp(0., 50.);
        }
        let steps = (self.acc_ms / 16.667).floor().min(3.) as usize;
        self.acc_ms -= steps as f64 * 16.667;
        for v in &mut self.items {
            let contact = ball.filter(|&b| v.net.near(b));
            if steps > 0 && (contact.is_some() || !v.net.sleeping) {
                for k in 0..steps {
                    v.net.step(contact, k == 0);
                }
                v.dirty = true;
            }
        }
    }
    pub(super) fn draw(&mut self, cam: &Camera, w: f32, h: f32, top: bool) {
        if self.items.is_empty() || (top && self.mode != 2) {
            return;
        }

        let matrix = cam.matrix(w, h);
        unsafe {
            macroquad::window::get_internal_gl()
                .quad_gl
                .push_model_matrix(matrix);
        }
        let pixel_budget = 2_000_000 / self.items.len();
        for v in &mut self.items {
            let (left, top_y) = cam.to_screen(v.bounds.0, w, h);
            let (right, bottom) = cam.to_screen(v.bounds.1, w, h);
            if right < 0. || bottom < 0. || left > w || top_y > h {
                continue;
            }
            if v.dirty {
                v.rebuild(self.mode);
                v.dirty = false;
            }
            if self.mode == 1 {
                v.shadow.draw();
                v.front.draw();
                continue;
            }
            let scale = cam.zoom.ceil().clamp(1., 4.) as u8;
            if v.sprites.as_ref().map(|s| s.scale) != Some(scale) {
                v.sprites = Sprites::build(&v.net, scale, pixel_budget);
            }
            if top {
                v.front.draw();
            }
            if let Some(s) = &v.sprites {
                let tex = if top { &s.frame } else { &s.shadow };
                draw_texture_ex(
                    tex,
                    s.origin.x as f32,
                    s.origin.y as f32,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(s.size.x as f32, s.size.y as f32)),
                        ..Default::default()
                    },
                );
            }
            if !top {
                v.shadow.draw();
            }
        }
        unsafe {
            macroquad::window::get_internal_gl()
                .quad_gl
                .pop_model_matrix();
        }
    }
}

#[derive(Default)]
struct Strips {
    meshes: Vec<Mesh>,
    used: usize,
}
impl Strips {
    fn reset(&mut self) {
        self.used = 0;
    }
    fn draw(&self) {
        for m in &self.meshes[..self.used] {
            draw_mesh(m);
        }
    }
    fn mesh(&mut self) -> &mut Mesh {
        if self.used == 0
            || self.meshes[self.used - 1].vertices.len() + 4 >= super::BATCH_VERTICES
            || self.meshes[self.used - 1].indices.len() + 6 >= super::BATCH_INDICES
        {
            if self.used == self.meshes.len() {
                self.meshes.push(Mesh {
                    vertices: Vec::new(),
                    indices: Vec::new(),
                    texture: None,
                });
            }
            let m = &mut self.meshes[self.used];
            m.vertices.clear();
            m.indices.clear();
            self.used += 1;
        }
        &mut self.meshes[self.used - 1]
    }
    fn strand(&mut self, line: &[Vec2], width: f64, offset: Vec2, color: impl Fn(Vec2) -> Color) {
        if line.len() < 2 {
            return;
        }
        let mut prev: Option<[Vertex; 2]> = None;
        let mut started = false;
        for (i, &p) in line.iter().enumerate() {
            let a = if i == 0 { line[1] - p } else { p - line[i - 1] };
            let b = if i + 1 == line.len() {
                a
            } else {
                line[i + 1] - p
            };
            let a = a.normalized().perp();
            let b = b.normalized().perp();
            let m = (a + b).normalized();
            let d = m * (0.5 * width / m.dot(b).max(0.5));
            let vertex = |q: Vec2| Vertex::new(q.x as f32, q.y as f32, 0., 0., 0., color(p));
            let pair = [vertex(p + offset - d), vertex(p + offset + d)];
            if let Some([l, r]) = prev {
                let m = self.mesh();

                if !started || m.vertices.is_empty() {
                    m.vertices.extend_from_slice(&[l, r]);
                }
                let i = (m.vertices.len() - 2) as u16;
                m.vertices.extend_from_slice(&pair);
                started = true;
                m.indices
                    .extend_from_slice(&[i, i + 1, i + 2, i + 2, i + 1, i + 3]);
            }
            prev = Some(pair);
        }
    }
}

fn curve(line: &mut Vec<Vec2>, points: impl Iterator<Item = Vec2>) {
    line.clear();
    let mut iter = points.peekable();
    let Some(first) = iter.next() else {
        return;
    };
    line.push(first);
    for p in std::iter::from_fn(|| {
        let p = iter.next()?;
        Some((p, iter.peek().copied()))
    }) {
        let start = *line.last().unwrap();
        let (p, next) = p;
        if let Some(q) = next {
            let end = (p + q) * 0.5;
            let bends = (p - (start + end) * 0.5).length();
            let parts = (bends.sqrt() * 1.5).ceil().clamp(1., 8.) as usize;
            for j in 1..=parts {
                let t = j as f64 / parts as f64;
                let q = start.lerp(p, t).lerp(p.lerp(end, t), t);
                if line.last().unwrap().distance_sq(q) > 1e-12 {
                    line.push(q);
                }
            }
        } else if start.distance_sq(p) > 1e-12 {
            line.push(p);
        }
    }
}
fn shadow_offset(net: &GoalNet) -> Vec2 {
    Vec2::new(0.55, 0.83) * (net.length() * 0.07).clamp(3., 11.)
}

fn roof_lift(n: &GoalNet, mode: usize) -> Vec2 {

    let (scale, max_length) = if mode == 2 { (0.68, 0.22) } else { (0.22, 0.15) };
    n.normal() * (n.depth * scale).min(n.length() * max_length)
}
impl NetView {
    fn rebuild(&mut self, mode: usize) {
        let n = &self.net;
        let offset = shadow_offset(n) * if mode == 2 { 0.8 } else { 0.42 };
        self.front.reset();
        self.shadow.reset();
        let line = &mut self.scratch;
        let lift = roof_lift(n, mode);
        let projected = |p: Vec2, j: usize| {
            let t = j as f64 / (n.ny - 1) as f64;

            p + lift * ((1. - t) * (1. - 0.55 * t))
        };
        let mut strand = |line: &[Vec2]| {
            let t_at = |p| (n.depth_at(p) / n.depth).clamp(0., 1.) as f32;
            self.shadow
                .strand(line, if mode == 2 { 2.0 } else { 1.6 }, offset, |_| {
                    Color::new(0.015, 0.02, 0.03, if mode == 2 { 0.24 } else { 0.12 })
                });
            self.front.strand(line, 0.95, Vec2::ZERO, |p| {
                let t = t_at(p);
                if mode == 1 {

                    Color::new(
                        0.80 - 0.17 * t,
                        0.87 - 0.17 * t,
                        0.94 - 0.14 * t,
                        0.72 - 0.40 * t,
                    )
                } else {
                    Color::new(
                        0.97 - 0.18 * t,
                        0.98 - 0.17 * t,
                        1.0 - 0.14 * t,
                        0.86 - 0.44 * t,
                    )
                }
            });
            self.front.strand(line, 0.34, -n.normal() * 0.2, |p| {
                let alpha = if mode == 2 { 0.42 } else { 0.24 };
                Color::new(1., 1., 1., alpha * (1. - 0.48 * t_at(p)))
            });
        };
        for col in n.nodes.chunks(n.ny) {
            curve(
                line,
                col.iter().enumerate().map(|(j, p)| projected(p.pos, j)),
            );
            strand(line);
        }
        for j in 1..n.ny {
            curve(
                line,
                n.nodes[j..]
                    .iter()
                    .step_by(n.ny)
                    .map(|p| projected(p.pos, j)),
            );
            strand(line);
        }
        let (a, b) = n.mouth();
        let frame = [a, a + lift, b + lift, b];
        let mouth = [a, b];
        let gauge = if mode == 2 {
            (n.post * 0.52).clamp(1.8, 3.8)
        } else {
            1.5
        };
        self.front.strand(&frame, gauge, Vec2::ZERO, |_| {
            Color::from_rgba(112, 129, 146, 242)
        });
        self.front
            .strand(&frame, 0.38 * gauge, -n.normal() * gauge * 0.2, |_| {
                Color::from_rgba(249, 252, 255, 236)
            });

        self.front.strand(&mouth, gauge * 0.92, Vec2::ZERO, |_| {
            Color::from_rgba(126, 143, 158, 236)
        });
        self.front
            .strand(&mouth, gauge * 0.3, -n.normal() * gauge * 0.18, |_| {
                Color::from_rgba(255, 255, 255, 218)
            });
        let (contour_width, contour_color) = if mode == 2 {
            (1.9, Color::from_rgba(177, 194, 212, 218))
        } else {
            (1.5, Color::from_rgba(240, 246, 252, 158))
        };

        self.front
            .strand(&n.contour, contour_width, Vec2::ZERO, |_| contour_color);
    }
}
impl Sprites {

    fn build(n: &GoalNet, scale: u8, pixels: usize) -> Option<Self> {
        let (a, b) = n.mouth();
        let so = (n.length() * 0.07).clamp(3., 11.);
        let off = shadow_offset(n);
        let bw = (n.post * 0.28).clamp(1.2, 3.2) * 2.;
        let pad = so * 1.8 + n.post + 14.;
        let lift = roof_lift(n, 2);
        let mut rails = vec![
            vec![a, b],
            vec![a, a + lift],
            vec![a + lift, b + lift],
            vec![b + lift, b],
        ];
        if let Some(left) = n.contour.first() {
            rails.push(vec![a, *left]);
        }
        if let Some(right) = n.contour.last() {
            rails.push(vec![b, *right]);
        }
        let mut lo = a;
        let mut hi = a;
        let outline = std::iter::once(a)
            .chain(n.contour.iter().copied())
            .chain(std::iter::once(b));
        let mut path = String::new();
        for p in outline {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
            write!(path, "{},{} ", p.x, p.y).ok()?;
        }
        for p in rails.iter().flatten().copied() {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let contour = &path;
        let origin = lo - Vec2::new(pad, pad);
        let size = hi - lo + Vec2::new(2. * pad, 2. * pad);
        let ss = f64::from(scale)
            .min(2048. / size.x)
            .min(2048. / size.y)
            .min((pixels as f64 / (size.x * size.y)).sqrt());
        if !ss.is_finite() || ss <= 0. {
            return None;
        }
        let doc = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="{} {} {} {}" preserveAspectRatio="none">"#,
            (size.x * ss).ceil().max(2.),
            (size.y * ss).ceil().max(2.),
            origin.x,
            origin.y,
            size.x,
            size.y
        );
        let tube = |width, color, alpha, dx, dy| {
            format!(
                r#"<polyline points="{contour}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" opacity="{alpha}" transform="translate({dx},{dy})"/>"#
            )
        };
        let rail_tube = |points: &[Vec2], width, color, alpha, dx, dy| {
            let mut points_text = String::new();
            for p in points {
                let _ = write!(points_text, "{},{} ", p.x, p.y);
            }
            format!(
                r#"<polyline points="{points_text}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round" opacity="{alpha}" transform="translate({dx},{dy})"/>"#
            )
        };
        let mid = (a + b) * 0.5;
        let deep = mid + n.normal() * n.depth;
        let mut sh = doc.clone();
        write!(sh,r##"<defs><linearGradient id="g" gradientUnits="userSpaceOnUse" x1="{}" y1="{}" x2="{}" y2="{}"><stop stop-color="#04080e" stop-opacity="0"/><stop offset=".55" stop-color="#04080e" stop-opacity=".05"/><stop offset="1" stop-color="#04080e" stop-opacity=".16"/></linearGradient><filter id="blur" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="{}"/></filter></defs><polygon points="{path}" fill="url(#g)"/><g transform="translate({},{})">"##,mid.x,mid.y,deep.x,deep.y,so*0.275,off.x,off.y).ok()?;
        let mut shape = tube(bw + 1.2, "black", 1., 0., 0.);
        for (p, r) in [(a, n.post), (b, n.post)]
            .into_iter()
            .chain(n.corners.iter().map(|p| (*p, bw * 0.85)))
        {
            write!(shape, r#"<circle cx="{}" cy="{}" r="{r}"/>"#, p.x, p.y).ok()?;
        }
        write!(sh,r#"<g filter="url(#blur)" opacity=".4">{shape}</g><g opacity=".26">{shape}</g></g></svg>"#).ok()?;
        let mut fr = doc;
        fr.push_str("<defs>");
        for (id, c1, c2, c3) in [
            ("lite", "#eef2f7", "#aeb9c6", "#7d8794"),
            ("post", "#e3e8ee", "#98a4b2", "#606a77"),
        ] {
            write!(fr,r#"<radialGradient id="{id}" fx="31%" fy="29%" r="51%"><stop stop-color="white"/><stop offset=".32" stop-color="{c1}"/><stop offset=".72" stop-color="{c2}"/><stop offset="1" stop-color="{c3}"/></radialGradient>"#).ok()?;
        }
        fr.push_str("</defs>");
        for (wd, col, alpha, x, y) in [
            (bw + 1.6, "#0c1017", 0.55, 0., 0.),
            (bw, "#aeb9c6", 1., 0., 0.),
            (bw * 0.42, "white", 0.85, -bw * 0.16, -bw * 0.2),
            (bw * 0.3, "#222a38", 0.45, bw * 0.2, bw * 0.24),
        ] {
            fr.push_str(&tube(wd, col, alpha, x, y));
        }

        for rail in &rails {
            fr.push_str(&rail_tube(rail, bw + 1.8, "#0b111a", 0.86, 0., 0.));
            fr.push_str(&rail_tube(rail, bw * 0.82, "#8391a0", 1., 0., 0.));
            fr.push_str(&rail_tube(
                rail,
                bw * 0.34,
                "#f5f8fc",
                0.94,
                -bw * 0.14,
                -bw * 0.18,
            ));
        }
        for (p, r, id) in n
            .corners
            .iter()
            .map(|p| (*p, bw * 0.9, "lite"))
            .chain([(a, n.post, "post"), (b, n.post, "post")])
        {
            write!(fr,r##"<circle cx="{}" cy="{}" r="{r}" fill="url(#{id})" stroke="#10161e" stroke-opacity=".5" stroke-width="{}"/>"##,p.x,p.y,(r*0.12).max(0.6)).ok()?;
        }
        fr.push_str("</svg>");
        let raster = crate::ui::paint::try_rasterize_svg;
        Some(Self {
            scale,
            size,
            origin,
            shadow: raster(&sh)?,
            frame: raster(&fr)?,
        })
    }
}

