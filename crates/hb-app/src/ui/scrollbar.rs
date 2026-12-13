use super::{screens::Canvas, Action};
use macroquad::prelude::{Color, Rect};
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Surface {
    Settings,
    Ranking,
    Music,
    Similar,
    Preview,
    Shelf(usize),
    Team(usize),
}
impl Surface {
    fn horizontal(self) -> bool {
        matches!(self, Self::Shelf(_))
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Model {
    pub surface: Surface,
    thumb: f32,
    start: f32,
    limit: f32,
}

pub(crate) fn layout(surface: Surface, r: Rect, current: f32, limit: f32) -> Option<(Model, Rect)> {
    if limit <= 0.0 {
        return None;
    }
    let horizontal = surface.horizontal();
    let span = if horizontal { r.w } else { r.h };
    if span < 12.0 {
        return None;
    }
    let thumb = (span / (limit + span)).clamp(12.0 / span, 1.0);
    let start = (current / limit).clamp(0.0, 1.0) * (1.0 - thumb);
    let model = Model { surface, thumb, start, limit };
    let rect = if horizontal {
        Rect::new(r.x + start * span, r.y + r.h / 2.0, (thumb * span).max(1.0), 3.0)
    } else {
        Rect::new(r.x + r.w / 2.0, r.y + start * span, 3.0, (thumb * span).max(1.0))
    };
    Some((model, rect))
}

pub fn paint(c: &mut Canvas, surface: Surface, r: Rect, current: f32, limit: f32, ink: Color) {
    if limit <= 0. {
        return;
    }
    let horiz = surface.horizontal();
    let span = if horiz { r.w } else { r.h };
    if span < 12. {
        return;
    }
    let thumb = (span / (limit + span)).clamp(12. / span, 1.);
    let start = (current / limit).clamp(0., 1.) * (1. - thumb);
    if horiz {
        c.ui.fill_round(
            r.x + start * span,
            r.y + r.h / 2.,
            (thumb * span).max(1.),
            3.,
            1.5,
            ink,
        );
    } else {
        c.ui.fill_round(
            r.x + r.w / 2.,
            r.y + start * span,
            3.,
            (thumb * span).max(1.),
            1.5,
            ink,
        );
    }
    c.hit(
        r.x,
        r.y,
        r.w,
        r.h,
        Action::ScrollThumb(Model {
            surface,
            thumb,
            start,
            limit,
        }),
    );
}
#[derive(Clone, Copy, Debug)]
pub(super) struct Capture {
    model: Model,
    r: Rect,
    grab: f32,
}
impl Capture {
    fn at(r: Rect, s: Surface, m: (f32, f32)) -> f32 {
        if s.horizontal() {
            (m.0 - r.x) / r.w.max(1.)
        } else {
            (m.1 - r.y) / r.h.max(1.)
        }
    }
    pub(super) fn new(model: Model, r: Rect, m: (f32, f32)) -> Self {
        let d = Self::at(r, model.surface, m) - model.start;
        Self {
            model,
            r,
            grab: if (0.0..=model.thumb).contains(&d) {
                d
            } else {
                model.thumb / 2.
            },
        }
    }
    pub(super) fn sample(self, m: (f32, f32)) -> (Surface, f32) {
        let s = self.model.surface;
        (
            s,
            ((Self::at(self.r, s, m) - self.grab) / (1. - self.model.thumb).max(f32::EPSILON))
                .clamp(0., 1.)
                * self.model.limit,
        )
    }
}
