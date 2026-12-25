use macroquad::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

struct Stamp(Mesh);
impl Stamp {
    fn new(n: usize, ring: bool, half: bool) -> Self {
        let mut mesh = Mesh {
            vertices: Vec::new(),
            indices: Vec::new(),
            texture: None,
        };

        let vertex = |x, y| Vertex::new(0., 0., 0., x, y, WHITE);
        if !ring {
            mesh.vertices.push(vertex(0., 0.));
        }
        let count = n + usize::from(half);
        for i in 0..count {
            let angle = (i as f32 / n as f32) * if half { PI } else { TAU }
                - if half { FRAC_PI_2 } else { 0. };
            let (dy, dx) = angle.sin_cos();
            mesh.vertices.push(vertex(dx, dy));
            if ring {
                mesh.vertices.push(vertex(dx, dy));
            }
        }
        for i in 0..n {
            let j = ((i + 1) % count) as u16;
            let i = i as u16;
            if ring {
                let (a, b) = (2 * i, 2 * j);
                mesh.indices.extend([a, a + 1, b, b, a + 1, b + 1]);
            } else {
                mesh.indices.extend([0, 1 + i, 1 + j]);
            }
        }
        Self(mesh)
    }
    fn draw(&mut self, cx: f32, cy: f32, radii: [f32; 2], ink: Color) {
        let ink = ink.into();
        for (i, v) in self.0.vertices.iter_mut().enumerate() {
            let r = radii[i & 1];
            v.position = vec3(cx + v.uv.x * r, cy + v.uv.y * r, 0.);
            v.color = ink;
        }
        draw_mesh(&self.0);
    }
}

pub(super) struct Circles {
    disc: Stamp,
    rim: Stamp,
    midfield: Stamp,
    half: Stamp,
}
impl Default for Circles {
    fn default() -> Self {
        Self {
            disc: Stamp::new(20, false, false),
            rim: Stamp::new(30, true, false),
            midfield: Stamp::new(60, true, false),
            half: Stamp::new(30, true, true),
        }
    }
}
impl Circles {
    pub(super) fn fill(&mut self, x: f32, y: f32, r: f32, color: Color) {
        self.disc.draw(x, y, [r, r], color);
    }
    pub(super) fn border(&mut self, x: f32, y: f32, r: f32, pen: f32, color: Color) {
   	 self.rim.draw(x, y, [(r - pen).max(0.), r], color);
    }
    pub(super) fn midfield(
        &mut self,
        x: f32,
        y: f32,
        r: f32,
        pen: f32,
        half: Option<bool>,
        color: Color,
    ) {
        let r = (r - pen / 2.).max(0.);
        match half {
            None => self.midfield.draw(x, y, [r, r + pen], color),
            Some(left) => {
                let sign = if left { -1. } else { 1. };
                self.half.draw(x, y, [sign * r, sign * (r + pen)], color);
            }
        }
    }
}
