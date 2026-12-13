use super::{marks, Camera, Stadium, Vec2};
use macroquad::prelude::{draw_mesh, Mesh, Texture2D, Vertex, WHITE};
use std::sync::{Arc, Weak};

#[derive(Default)]
pub(super) struct PitchImage {
    map: Weak<Stadium>,
    mask: Option<Mesh>,
}
impl PitchImage {
    pub fn draw(
        &mut self,
        image: &Texture2D,
        map: &Arc<Stadium>,
        camera: &Camera,
        w: f32,
        h: f32,
    ) -> bool {
        if self.map.as_ptr() != Arc::as_ptr(map) {
            self.map = Arc::downgrade(map);
            self.mask = mask(map);
        }
        let Some(mesh) = &mut self.mask else {
            return false;
        };
        mesh.texture = Some(image.clone());
        unsafe {
            macroquad::window::get_internal_gl()
                .quad_gl
                .push_model_matrix(camera.matrix(w, h));
        }
        draw_mesh(mesh);
        unsafe {
            macroquad::window::get_internal_gl()
                .quad_gl
                .pop_model_matrix();
        }
        mesh.texture = None;
        true
    }
}

fn mask(map: &Stadium) -> Option<Mesh> {
    let border = marks::border(map);

    if !(4..=513).contains(&border.len()) || !marks::inside_loop(&border, Vec2::ZERO) {
        return None;
    }
    let bg = &map.background;
    let half = |background: f64, stadium: f64| {
        if background > 0. {
            background + 250.
        } else {
            stadium.max(1.)
        }
    };
    let (hw, hh) = (half(bg.width, map.width), half(bg.height, map.height));
    let mut mesh = Mesh {
        vertices: vec![],
        indices: vec![],
        texture: None,
    };

    let mut ys: Vec<_> = border.iter().map(|p| p.y).collect();
    ys.sort_unstable_by(f64::total_cmp);
    ys.dedup();
    let mut spans = Vec::new();
    for band in ys.windows(2) {
        let (lo, hi) = (band[0], band[1]);
        spans.clear();
        for edge in border.windows(2) {
            let (a, b) = (edge[0], edge[1]);
            if hi > a.y.max(b.y) || lo < a.y.min(b.y) {
                continue;
            }
            let x = |y| a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y));
            spans.push((x(lo), x(hi)));
        }
        if spans.len() % 2 != 0 {
            return None;
        }
        spans.sort_unstable_by(|(al, ah), (bl, bh)| (al + ah).total_cmp(&(bl + bh)));
        for pair in spans.chunks_exact(2) {
            if mesh.vertices.len() + 4 >= super::BATCH_VERTICES
                || mesh.indices.len() + 6 >= super::BATCH_INDICES
            {
                return None;
            }
            let i = mesh.vertices.len() as u16;
            mesh.vertices.extend(
                [
                    (pair[0].0, lo),
                    (pair[1].0, lo),
                    (pair[1].1, hi),
                    (pair[0].1, hi),
                ]
                .map(|(x, y)| {
                    Vertex::new(
                        x as f32,
                        y as f32,
                        0.,
                        (0.5 + x / (2. * hw)) as f32,
                        (0.5 + y / (2. * hh)) as f32,
                        WHITE,
                    )
                }),
            );
            mesh.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        }
    }
    (!mesh.indices.is_empty()).then_some(mesh)
}
