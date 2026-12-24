use super::{canvas_rgb, nets::Nets, Camera, SettingsState, Stadium, Vec2};
use macroquad::prelude::{draw_mesh, Color, Mesh, Vertex};
use std::sync::{Arc, Weak};
const EDGES_PER_BATCH: usize = (super::BATCH_VERTICES - 1) / 4;

const MAX_CACHED_EDGES: usize = 255 * 96;

fn bend(s: &hb_core::Segment) -> Option<Vec2> {
    let hb_core::SegmentShape::Arc { center, .. } = s.shape else {
        return None;
    };
    let n = s.lines.len();

    if n < 2 || center.length_sq() < 1e-12 {
        return None;
    }

    let mid = &s.lines[n / 2];
    Some(if n % 2 == 0 {
        mid.a
    } else {
        mid.a.lerp(mid.b, 0.5)
    })
}
pub(super) fn straight_edges(
    map: &Stadium,
    s: &hb_core::Segment,
    mut line: impl FnMut(Vec2, Vec2),
) {
    let a = map.vertexes[s.v0].position;
    let b = map.vertexes[s.v1].position;
    if let Some(m) = bend(s) {
        line(a, m);
        line(m, b);
    } else {
        line(a, b);
    }
}
#[derive(Default)]
pub(super) struct Walls {
    map: Weak<Stadium>,
    style: (bool, bool, usize, u64),
    batches: Vec<Mesh>,
    immediate: bool,
}
impl Walls {
    fn prepare(
        &mut self,
        map: &Arc<Stadium>,
        settings: &SettingsState,
        nets: &Nets,
        zoom: f64,
    ) {
        let half = if settings.opt_lines {
            (0.75 / zoom.max(0.05)).max(0.75)
        } else {
            1.5
        };
        let half = (half * 4.0).ceil() / 4.0;
        let style = (
            settings.opt_lines,
            settings.opt_straight,
            settings.goal_net,
            half.to_bits(),
        );
        let key = Arc::downgrade(map);
        if Weak::ptr_eq(&key, &self.map) && style == self.style {
            return;
        }
        self.map = key;
        self.style = style;
        self.batches.clear();
        let visible = |i: usize, s: &hb_core::Segment| s.vis && !nets.hidden(i);
        let count: usize = map
            .segments
            .iter()
            .enumerate()
            .filter(|(i, s)| visible(*i, s))
            .map(|(_, s)| {
                if style.1 {
                    1 + usize::from(bend(s).is_some())
                } else {
                    s.lines.len()
                }
            })
            .sum();
        self.immediate = count > MAX_CACHED_EDGES;
        if self.immediate {
            return;
        }
        for (i, s) in map.segments.iter().enumerate() {
            if !visible(i, s) {
                continue;
            }
            if style.1 {
                straight_edges(map, s, |a, b| self.line(a, b, half, canvas_rgb(s.color)));
            } else {
                for l in &s.lines {
                    self.line(l.a, l.b, half, canvas_rgb(s.color));
                }
            }
        }
    }
    fn line(&mut self, a: Vec2, b: Vec2, half: f64, color: Color) {
        let delta = b - a;
        let len = delta.length();
        if len <= f64::EPSILON || !len.is_finite() {
            return;
        }
        let n = Vec2::new(-delta.y, delta.x) * (half / len);
        if !self
            .batches
            .last()
            .is_some_and(|m| m.vertices.len() < 4 * EDGES_PER_BATCH)
        {
            self.batches.push(Mesh {
                vertices: Vec::new(),
                indices: Vec::new(),
                texture: None,
            });
        }
        let m = self.batches.last_mut().unwrap();
        let i = m.vertices.len() as u16;
        m.vertices.extend(
            [a + n, a - n, b + n, b - n]
                .map(|p| Vertex::new(p.x as f32, p.y as f32, 0., 0., 0., color)),
        );
        m.indices
            .extend_from_slice(&[i, i + 1, i + 2, i + 2, i + 1, i + 3]);
    }
    pub(super) fn draw(
        &mut self,
        map: &Arc<Stadium>,
        cam: &Camera,
        w: f32,
        h: f32,
        settings: &SettingsState,
        nets: &Nets,
    ) {
        self.prepare(map, settings, nets, cam.zoom as f64);
        if self.immediate {
            super::draw_segments(map, cam, w, h, settings, nets);
            return;
        }
        if self.batches.is_empty() {
            return;
        }
        unsafe {
            macroquad::window::get_internal_gl()
                .quad_gl
                .push_model_matrix(cam.matrix(w, h));
        }
        for m in &self.batches {
            draw_mesh(m);
        }
        unsafe {
            macroquad::window::get_internal_gl()
                .quad_gl
                .pop_model_matrix();
        }
    }
}
