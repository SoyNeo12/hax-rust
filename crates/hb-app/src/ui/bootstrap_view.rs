use macroquad::prelude::Color;

use super::screens::Canvas;
use super::paint;
use crate::content::bootstrap::{self, Bootstrap};

fn color(hex: u32) -> Color {
    Color::new(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    )
}

pub struct Layout {
    pub retry: Option<macroquad::math::Rect>,
}

pub fn draw(state: &Bootstrap, c: &mut Canvas) -> Layout {
    let w = c.width();
    let h = c.height();
    c.hit_blocker(0., 0., w, h);
    c.ui.fill_rect(
        0.0,
        0.0,
        w,
        h,
        Color::new(0x11 as f32 / 255.0, 0x11 as f32 / 255.0, 0x1b as f32 / 255.0, 0.96),
    );

    let width = 420.0_f32.min(w - 40.0);
    let dialog_h = if state.failed() { 210.0 } else { 176.0 };
    let x = w / 2.0 - width / 2.0;
    let y = h / 2.0 - dialog_h / 2.0;
    c.ui.fill_round(x, y, width, dialog_h, 14.0, color(0x1e1e2e));
    c.ui.stroke_round(x, y, width, dialog_h, 1.0, 1.0, color(0x45475a));

    c.ui.text_centered(
        "Preparando PandaRust",
        x + width / 2.0,
        paint::baseline(y + 22.0, 24.0, 15.0),
        15.0,
        color(0xcdd6f4),
        true,
    );
    c.ui.text_centered(
        "Instalando componentes necesarios",
        x + width / 2.0,
        paint::baseline(y + 50.0, 18.0, 11.0),
        11.0,
        color(0xa6adc8),
        false,
    );

    let step = state.state.step.clamp(1, bootstrap::TOTAL_STEPS);
    let name = state.state.name;
    let status = format!("Instalando {} {}/{}", name.to_lowercase(), step, bootstrap::TOTAL_STEPS);
    c.ui.text_centered(
        &status,
        x + width / 2.0,
        paint::baseline(y + 82.0, 20.0, 13.0),
        13.0,
        color(0xf5e0dc),
        true,
    );

    let detail = state.state.error.as_deref().unwrap_or(&state.state.detail);
    let detail_color = if state.failed() { color(0xf38ba8) } else { color(0xa6adc8) };
    c.ui.text_centered(
        detail,
        x + width / 2.0,
        paint::baseline(y + 106.0, 18.0, 10.5),
        10.5,
        detail_color,
        false,
    );

    let bar_x = x + 28.0;
    let bar_y = y + 136.0;
    let bar_w = width - 56.0;
    c.ui.fill_round(bar_x, bar_y, bar_w, 8.0, 4.0, color(0x313244));
    let pct = progress_pct(state);
    let fill = (bar_w * pct).max(if state.failed() { 0.0 } else { 2.0 });
    let bar_color = if state.failed() { color(0xf38ba8) } else { color(0x89b4fa) };
    c.ui.fill_round(bar_x, bar_y, fill, 8.0, 4.0, bar_color);

    let mut retry = None;
    if state.failed() {
        let bw = c.ui.width("Reintentar", 12.0, true) + 38.0;
        let bx = x + width / 2.0 - bw / 2.0;
        let by = y + 160.0;
        let hover = c.hovered(bx, by, bw, 32.0);
        c.ui.fill_round(bx, by, bw, 32.0, 16.0, if hover { color(0xb4d7ff) } else { color(0x89b4fa) });
        c.ui.text_centered("Reintentar", x + width / 2.0, paint::baseline(by, 32.0, 12.0), 12.0, color(0x1e1e2e), true);
        retry = Some(macroquad::math::Rect::new(bx, by, bw, 32.0));
    }

    Layout { retry }
}

fn progress_pct(state: &Bootstrap) -> f32 {
    let base = ((state.state.step.saturating_sub(1)) as f32) / (bootstrap::TOTAL_STEPS as f32);
    let step_frac = match state.state.total {
        Some(total) if total > 0 => (state.state.bytes as f32 / total as f32).clamp(0.0, 1.0),
        _ => if state.failed() { 0.0 } else { 0.08 },
    };
    (base + step_frac / (bootstrap::TOTAL_STEPS as f32)).clamp(0.0, 1.0)
}
