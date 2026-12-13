use macroquad::prelude::Color;

use super::screens::Canvas;
use super::{paint, Action};
use crate::content::updater::{UpdaterState, UPDATE_BUTTON_LABEL};

fn color(hex: u32) -> Color {
    Color::new(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
        1.0,
    )
}

pub fn draw(state: &UpdaterState, c: &mut Canvas) {
    let w = c.width();
    let h = c.height();
    c.hit_blocker(0., 0., w, h);
    c.ui.fill_rect(
        0.0,
        0.0,
        w,
        h,
        Color::new(
            0x11 as f32 / 255.0,
            0x11 as f32 / 255.0,
            0x1b as f32 / 255.0,
            0.8,
        ),
    );

    let width = 320.0_f32.min(w - 32.0);
    let dialog_h = if state.applying { 154.0 } else { 112.0 };
    let x = w / 2.0 - width / 2.0;
    let y = h / 2.0 - dialog_h / 2.0;
    c.ui.fill_round(x, y, width, dialog_h, 12.0, color(0x1e1e2e));
    c.ui.stroke_round(x, y, width, dialog_h, 12.0, 1.0, color(0x313244));

    c.ui.text_centered(
        &state.title,
        x + width / 2.0,
        paint::baseline(y + 22.0, 24.0, 14.0),
        14.0,
        color(0xcdd6f4),
        false,
    );

    if state.applying {
        c.ui.text_centered(
            &state.status,
            x + width / 2.0,
            paint::baseline(y + 62.0, 16.0, 12.0),
            12.0,
            color(0xa6adc8),
            false,
        );
        let bar_x = x + 26.0;
        let bar_y = y + 88.0;
        let bar_w = width - 52.0;
        c.ui.fill_round(bar_x, bar_y, bar_w, 6.0, 3.0, color(0x313244));
        let fill = (bar_w * state.percent.clamp(0, 100) as f32 / 100.0).max(1.0);
        c.ui.fill_round(
            bar_x,
            bar_y,
            fill,
            6.0,
            3.0,
            if state.error_bar {
                color(0xf38ba8)
            } else {
                color(0xa6e3a1)
            },
        );
    } else {
        let bw = c.ui.width(UPDATE_BUTTON_LABEL, 13.0, true) + 40.0;
        let bx = x + width / 2.0 - bw / 2.0;
        let by = y + 64.0;
        let hover = c.hovered(bx, by, bw, 34.0);
        c.ui.fill_round(
            bx,
            by,
            bw,
            34.0,
            17.0,
            if hover {
                color(0xc6e7a4)
            } else {
                color(0xa6e3a1)
            },
        );
        c.ui.text_centered(
            UPDATE_BUTTON_LABEL,
            x + width / 2.0,
            paint::baseline(by, 34.0, 13.0),
            13.0,
            color(0x1e1e2e),
            true,
        );
        c.hit(bx, by, bw, 34.0, Action::UpdaterApply);
    }
}
