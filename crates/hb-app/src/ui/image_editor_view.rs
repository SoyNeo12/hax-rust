use macroquad::prelude::*;

use super::paint;
use super::screens::Canvas;
use super::{theme, Action, ImageEditorState};
use crate::content::image_data;
use crate::content::image_fit::{ImageFit, ImageKind};

pub const EDITOR_RADIUS: f32 = 96.0;
const VIEWPORT: f32 = 240.0;
const BOX_W: f32 = 300.0;
const BOX_H: f32 = 400.0;

#[derive(Debug)]
pub(super) struct Preview {
    source: image::RgbaImage,
    last: Option<(ImageFit, Texture2D)>,
}
impl Preview {
    pub(super) fn decode(uri: &str) -> Option<Self> {
        let (_, bytes) = image_data::decode_data_uri(uri)?;
        let img = image::load_from_memory(&bytes).ok()?;
        let source = if img.width().max(img.height()) > 2048 {
            img.thumbnail(2048, 2048)
        } else {
            img
        }
        .into_rgba8();
        Some(Self { source, last: None })
    }
    pub(super) fn pixels(&self, fit: ImageFit) -> image::RgbaImage {
        let size = VIEWPORT as u32;
        image_data::rasterise_editor_preview(
            &self.source,
            fit,
            size,
            size,
            EDITOR_RADIUS as u32,
        )
    }
    fn texture(&mut self, fit: ImageFit) -> &Texture2D {
        if self.last.as_ref().is_none_or(|(old, _)| *old != fit) {
            let size = VIEWPORT as u32;
            let pixels = self.pixels(fit);
            if let Some((old, tex)) = self.last.as_mut() {
                tex.update_from_bytes(size, size, pixels.as_raw());
                *old = fit;
            } else {
                self.last = Some((
                    fit,
                    Texture2D::from_rgba8(size as u16, size as u16, pixels.as_raw()),
                ));
            }
        }
        &self.last.as_ref().unwrap().1
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ImageEditorLayout {
    pub backdrop: Rect,
    pub box_rect: Rect,
    pub canvas: Rect,
    pub slider: Rect,
    pub reset: Rect,
    pub done: Rect,
}

pub fn layout(width: f32, height: f32) -> ImageEditorLayout {
    let box_rect = Rect::new((width - BOX_W) * 0.5, (height - BOX_H) * 0.5, BOX_W, BOX_H);
    let canvas = Rect::new(box_rect.x + 30.0, box_rect.y + 48.0, VIEWPORT, VIEWPORT);
    let slider = Rect::new(box_rect.x + 62.0, box_rect.y + 301.0, 176.0, 12.0);
    let reset = Rect::new(box_rect.x + 32.0, box_rect.y + 351.0, 104.0, 34.0);
    let done = Rect::new(box_rect.x + 164.0, box_rect.y + 351.0, 104.0, 34.0);
    ImageEditorLayout {
        backdrop: Rect::new(0.0, 0.0, width, height),
        box_rect,
        canvas,
        slider,
        reset,
        done,
    }
}

pub fn zoom_from_mouse(mouse: (f32, f32), slider: Rect) -> f64 {
    let fraction = ((mouse.0 - slider.x) / slider.w).clamp(0.0, 1.0);
    (1.0 + fraction * 3.0) as f64
}

pub fn draw(c: &mut Canvas, editor: &mut ImageEditorState) -> ImageEditorLayout {
    let l = layout(c.width(), c.height());
    c.hit_blocker(0., 0., c.width(), c.height());
    draw_rectangle(
        l.backdrop.x,
        l.backdrop.y,
        l.backdrop.w,
        l.backdrop.h,
        Color::new(4.0 / 255.0, 7.0 / 255.0, 6.0 / 255.0, 0.66),
    );
    c.hit(
        l.backdrop.x,
        l.backdrop.y,
        l.backdrop.w,
        l.backdrop.h,
        Action::ImageEditorCommit,
    );

    c.ui.fill_round(
        l.box_rect.x,
        l.box_rect.y,
        l.box_rect.w,
        l.box_rect.h,
        20.0,
        theme::get().PANEL3_A,
    );
    c.ui.stroke_round(
        l.box_rect.x,
        l.box_rect.y,
        l.box_rect.w,
        l.box_rect.h,
        20.0,
        1.0,
        theme::get().accent(0.42),
    );

    c.hit(
        l.box_rect.x,
        l.box_rect.y,
        l.box_rect.w,
        l.box_rect.h,
        Action::ImageEditorNoop,
    );

    let title = match editor.kind {
        ImageKind::Ball => "Ajustar pelota",
        ImageKind::Avatar => "Ajustar avatar",
    };
    c.ui.text_centered(
        title,
        l.box_rect.x + l.box_rect.w * 0.5,
        paint::baseline(l.box_rect.y + 18.0, 18.0, 15.0),
        15.0,
        theme::get().TEXT_HEAD,
        true,
    );

    let circle_fill = if editor.kind == ImageKind::Ball {
        Color::new(1.0, 1.0, 1.0, 1.0)
    } else {
        Color::new(120.0 / 255.0, 200.0 / 255.0, 130.0 / 255.0, 0.22)
    };
    draw_circle(
        l.canvas.x + VIEWPORT * 0.5,
        l.canvas.y + VIEWPORT * 0.5,
        EDITOR_RADIUS,
        circle_fill,
    );
    draw_circle_lines(
        l.canvas.x + VIEWPORT * 0.5,
        l.canvas.y + VIEWPORT * 0.5,
        EDITOR_RADIUS,
        2.0,
        Color::new(0.0, 0.0, 0.0, 0.6),
    );

    draw_texture_ex(
        editor.preview.texture(editor.fit),
        l.canvas.x,
        l.canvas.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(VIEWPORT, VIEWPORT)),
            ..Default::default()
        },
    );
    c.hit(
        l.canvas.x,
        l.canvas.y,
        l.canvas.w,
        l.canvas.h,
        Action::ImageEditorPanStart,
    );

    c.ui.text(
        "Zoom",
        l.box_rect.x + 20.0,
        paint::baseline(l.slider.y, l.slider.h, 12.0),
        12.0,
        theme::get().TEXT_DIM,
        false,
    );
    c.ui.fill_round(
        l.slider.x,
        l.slider.y + 4.0,
        l.slider.w,
        4.0,
        2.0,
        Color::new(1.0, 1.0, 1.0, 0.18),
    );
    let fraction = ((editor.fit.zoom - 1.0) / 3.0).clamp(0.0, 1.0) as f32;
    c.ui.fill_round(
        l.slider.x,
        l.slider.y + 4.0,
        l.slider.w * fraction,
        4.0,
        2.0,
        theme::get().ACCENT,
    );
    draw_circle(
        l.slider.x + l.slider.w * fraction,
        l.slider.y + 6.0,
        6.0,
        theme::get().ACCENT,
    );
    c.hit(
        l.slider.x - 6.0,
        l.slider.y - 6.0,
        l.slider.w + 12.0,
        24.0,
        Action::ImageEditorZoomStart,
    );
    let zoom_label = format!("{:.2}x", editor.fit.zoom);
    c.ui.text(
        &zoom_label,
        l.box_rect.x + 245.0,
        paint::baseline(l.slider.y, l.slider.h, 12.0),
        12.0,
        theme::get().TEXT_SOFT,
        false,
    );

    c.ui.text_centered(
        "Arrastrá la imagen para moverla",
        l.box_rect.x + l.box_rect.w * 0.5,
        paint::baseline(l.box_rect.y + 329.0, 16.0, 12.0),
        12.0,
        theme::get().TEXT_DIM,
        false,
    );

    editor_button(c, l.reset, "Restablecer", false, Action::ImageEditorReset);
    editor_button(c, l.done, "Listo", true, Action::ImageEditorCommit);
    l
}

fn editor_button(c: &mut Canvas, rect: Rect, label: &str, primary: bool, action: Action) {
    let hover = c.hovered(rect.x, rect.y, rect.w, rect.h);
    let color = if primary {
        if hover {
            theme::get().BTN_HOVER_A
        } else {
            theme::get().BTN_A
        }
    } else if hover {
        theme::get().accent(0.18)
    } else {
        Color::new(1.0, 1.0, 1.0, 0.075)
    };
    c.ui.fill_round(rect.x, rect.y, rect.w, rect.h, 9.0, color);
    if !primary {
        c.ui.stroke_round(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            9.0,
            1.0,
            Color::new(1.0, 1.0, 1.0, 0.09),
        );
    }
    c.ui.text_centered(
        label,
        rect.x + rect.w * 0.5,
        paint::baseline(rect.y, rect.h, 13.0),
        13.0,
        theme::get().TEXT_HEAD,
        true,
    );
    c.hit(rect.x, rect.y, rect.w, rect.h, action);
}

