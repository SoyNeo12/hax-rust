use super::*;
use macroquad::prelude::{Rect, WHITE};
const HEADER: f32 = 36.;
fn cols(width: f32) -> usize {
    (((width + 6.) / 70.).floor() as usize).clamp(1, 3)
}
fn first_h(w: f32) -> f32 {
    149. + 6usize.div_ceil(cols(w - 44.)) as f32 * 34.
}
fn body(w: f32) -> f32 {
    20. + 32. + 32. + first_h(w) + 202. + 70. + 162.
}
fn bounds(sw: f32, sh: f32, header: f32, pos: Option<(f32, f32)>) -> Rect {
    let w = (sw - 28.).clamp(1., 300.);
    let h = (HEADER + body(w)).min((sh - header - 28.).max(1.));
    let (x, y) = pos.unwrap_or((sw - 14. - w, sh - 14. - h));
    Rect::new(
        x.clamp(0., (sw - 30.).max(0.)),
        y.clamp(header.min(sh), (sh - 30.).max(header.min(sh))),
        w,
        h,
    )
}
fn bounds_scaled(sw: f32, sh: f32, header: f32, pos: Option<(f32, f32)>, scale: f32) -> Rect {
    let scale = scale.max(0.1);
    let logical_w = (sw / scale - 28.0).clamp(1.0, 300.0);
    let w = logical_w * scale;
    let h = ((HEADER + body(logical_w)) * scale).min((sh - header - 28.0 * scale).max(scale));
    let (x, y) = pos.unwrap_or((sw - 14.0 * scale - w, sh - 14.0 * scale - h));
    Rect::new(
        x.clamp(0.0, (sw - 30.0 * scale).max(0.0)),
        y.clamp(header.min(sh), (sh - 30.0 * scale).max(header.min(sh))),
        w,
        h,
    )
}

pub(super) fn external_layout(
    sw: f32,
    sh: f32,
    header: f32,
    scale: f32,
) -> Option<(Rect, f32, f32, f32)> {
    write(|editor| {
        let scale = scale.max(0.1);
        let rect = bounds_scaled(sw, sh, header, editor.preview_pos, scale);
        let content_height = body(rect.w / scale);
        let max = (HEADER + content_height + 2.0 - rect.h / scale).max(0.0);
        editor.preview_scale = scale;
        editor.preview_scroll = editor.preview_scroll.min(max);
        editor.preview_target = editor.preview_target.min(max);
        editor.preview_bounds = rect;
        (rect, editor.preview_scroll, scale, content_height)
    })
}

pub(super) fn scroll(mouse: (f32, f32), delta: f32) -> bool {
    write(|e| {
        let r = e.preview_bounds;
        if !r.contains(mouse.into()) {
            return false;
        }
        let scale = e.preview_scale.max(0.1);
        let logical_delta = delta / scale;
        e.preview_target = (e.preview_target - super::super::anim::wheel_pixels(logical_delta, 48.))
            .clamp(0., (HEADER + body(r.w / scale) + 2.0 - r.h / scale).max(0.));
        true
    })
    .unwrap_or(false)
}
pub(super) fn tick(dt: f32, reduced: bool) {
    write(|e| {
        e.preview_scroll =
            super::super::anim::scroll_position(e.preview_scroll, e.preview_target, dt, reduced)
    });
}
pub(super) fn paint(c: &mut Canvas, header: f32) {
    let Some((r, scroll)) = write(|e| {
        let r = bounds(c.width(), c.height(), header, e.preview_pos);
        e.preview_scale = 1.0;
        let max = (HEADER + body(r.w) + 2.0 - r.h).max(0.);
        e.preview_target = e.preview_target.min(max);
        e.preview_scroll = e.preview_scroll.min(max);
        e.preview_bounds = r;
        (r, e.preview_scroll)
    }) else {
        return;
    };
    let p = theme::get();
    c.hit_blocker(r.x, r.y, r.w, r.h);
    c.ui.soft_shadow(
        r.x,
        r.y,
        r.w,
        r.h,
        16.,
        20.,
        6.,
        Color::new(0., 0., 0., 0.48),
    );
    c.ui.fill_vgrad_round(r.x, r.y, r.w, r.h, 16., p.BODY_A, p.BODY_C);
    c.ui.stroke_round(r.x, r.y, r.w, r.h, 16., 1., Color::new(1., 1., 1., 0.12));
    c.ui.fill_vgrad_round4(
        r.x,
        r.y,
        r.w,
        HEADER,
        [16., 16., 0., 0.],
        p.HEAD_A,
        p.HEAD_B,
    );
    c.ui.fill_round(r.x + 12., r.y + 14., 9., 9., 4.5, p.ACCENT);
    c.ui.text(
        "Vista previa",
        r.x + 29.,
        paint::baseline(r.y, HEADER, 12.),
        12.,
        p.TEXT_HEAD,
        true,
    );
    c.ui.text("≡", r.right() - 24., r.y + 23., 13., p.TEXT_DIM, true);
    c.hit(
        r.x,
        r.y,
        r.w,
        HEADER,
        Action::ThemeEditor(ThemeEditorAction::DragStart),
    );
    let inner = Rect::new(
        r.x + 1.,
        r.y + HEADER,
        (r.w - 2.).max(1.),
        (r.h - HEADER - 2.).max(1.),
    );
    c.ui.clip(inner);
    let x = r.x + 10.;
    let w = (r.w - 20.).max(1.);
    let xx = x + 12.;
    let ww = (w - 24.).max(1.);
    let mut y = inner.y + 10. - scroll;
    let panel = |y, h, a, b| c.ui.fill_vgrad_round(x, y, w, h, 10., a, b);
    panel(y, 32., p.HEAD_A, p.HEAD_C);
    c.ui.text("Panda · sala", xx, y + 21., 12., p.TEXT_HEAD, true);
    for i in 1..=3 {
        c.ui.fill_round(x + w - 10. - i as f32 * 12., y + 13., 7., 7., 3.5, p.ACCENT);
    }
    y += 40.;
    let card = first_h(r.w);
    panel(y, card, p.PANEL_A, p.PANEL_B);
    let mut line = y + 11.;
    for (t, ink, size, h, bold) in [
        ("Título de sala", p.TEXT_HEAD, 13., 23., true),
        ("Header de sección", p.TEXT_HEAD, 11., 20., true),
        ("Texto normal para leer.", p.TEXT, 11., 15., false),
        ("Texto suave de apoyo.", p.TEXT_SOFT, 11., 15., false),
        ("Texto medio de campos.", p.TEXT_MID, 11., 15., false),
        ("Texto tenue y pequeño.", p.TEXT_DIM, 11., 15., false),
        (
            "Texto apagado, casi invisible.",
            p.TEXT_MUTED,
            11.,
            15.,
            false,
        ),
    ] {
        c.ui.text(t, xx, paint::baseline(line, 15., size), size, ink, bold);
        line += h;
    }
    let n = cols(ww);
    let bw = ((ww + 6.) / n as f32 - 6.).max(1.);
    for (i, (label, a, b)) in [
        ("Jugar", p.BTN_A, p.BTN_B),
        ("Hover", p.BTN_HOVER_A, p.BTN_HOVER_B),
        ("Listo", p.BTN_HOVER_A, p.OK_B),
        ("Aceptar", p.GREEN_A, p.GREEN_B),
        ("Prohibir", p.RED_A, p.RED_B),
        ("+ Monedas", p.GOLD, p.GOLD),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = xx + (i % n) as f32 * (bw + 6.);
        let by = line + 9. + (i / n) as f32 * 34.;
        c.ui.fill_vgrad_round(bx, by, bw, 28., 9., a, b);
        c.ui.text_centered(
            label,
            bx + bw / 2.,
            paint::baseline(by, 28., 11.),
            11.,
            if i == 5 { p.STRONG } else { WHITE },
            true,
        );
    }
    y += card + 8.;
    panel(y, 202., p.PANEL2_A, p.PANEL2_B);
    for (i, (label, ink)) in [
        ("Escribí tu nombre…", p.INPUT),
        ("Campo secundario", p.INPUT_SOFT),
    ]
    .into_iter()
    .enumerate()
    {
        let by = y + 15. + i as f32 * 38.;
        c.ui.fill_round(xx, by, ww, 29., 9., ink);
        c.ui.text(label, xx + 10., by + 19., 11., p.TEXT_MID, false);
    }
    let third = (ww - 12.) / 3.;
    for (i, (label, a)) in [("Chip", p.CHIP), ("Verde", p.GREEN_A), ("Rojo", p.RED_A)]
        .into_iter()
        .enumerate()
    {
        let bx = xx + i as f32 * (third + 6.);
        c.ui.fill_round(bx, y + 91., third, 19., 9., a);
        c.ui.text_centered(label, bx + third / 2., y + 104., 9., WHITE, true);
    }
    c.ui.stroke_round(xx, y + 119., ww, 28., 9., 1., p.FOCUS);
    c.ui.text("Foco en botón", xx + 10., y + 137., 10., p.TEXT_SOFT, false);
    let unit = (ww - 10.) / 4.;
    for (i, span) in [1., 1., 2.].into_iter().enumerate() {
        c.ui.fill_round(
            xx + i as f32 * (unit + 5.),
            y + 156.,
            unit * span,
            8.,
            4.,
            if i == 2 { p.BTN_A } else { p.ACCENT },
        );
    }
    c.ui.text(
        "Títulos destacados",
        xx,
        y + 185.,
        10.,
        p.ACCENT_BRIGHT,
        true,
    );
    y += 210.;
    panel(y, 70., p.PANEL3_A, p.PANEL3_B);
    for (i, (label, a)) in [
        ("Cover", p.COVER_RGB),
        ("Strong", p.STRONG_RGB),
        ("Replay", p.REPLAY_RGB),
    ]
    .into_iter()
    .enumerate()
    {
        let bx = xx + i as f32 * (third + 6.);
        c.ui.fill_round(bx, y + 11., third, 29., 8., a);
        c.ui.text_centered(label, bx + third / 2., y + 34., 8., WHITE, true);
    }
    c.ui.fill_round(xx, y + 49., ww, 8., 4., p.LOADER_RGB);
    y += 78.;
    panel(y, 162., p.PANEL4_A, p.PANEL4_B);
    for (i, (a, b)) in [(p.MUSIC_A, p.MUSIC_B), (p.MUSIC_H_A, p.MUSIC_H_B)]
        .into_iter()
        .enumerate()
    {
        let by = y + 14. + i as f32 * 17.;
        c.ui.fill_round(xx, by, ww, 10., 5., b);
        c.ui.fill_round(xx, by, ww * 0.45, 10., 5., a);
    }
    for (i, t) in ["Jugador 1", "Jugador 2"].into_iter().enumerate() {
        let by = y + 49. + i as f32 * 31.;
        c.ui.fill_vgrad_round(xx, by, ww, 24., 8., p.PANEL2_A, p.PANEL2_B);
        c.ui.text(t, xx + 10., by + 16., 10., p.TEXT_SOFT, false);
        c.ui.fill_round(xx + ww - 26., by + 9., 16., 6., 3., p.ACCENT);
    }
    c.ui.fill_vgrad_round(xx, y + 115., ww, 30., 8., p.PANEL5_A, p.PANEL5_B);
    c.ui.text("Aviso importante", xx + 10., y + 135., 10., p.TEXT, false);
    c.ui.unclip();
    super::super::scrollbar::paint(
        c,
        super::super::scrollbar::Surface::Preview,
        Rect::new(r.right() - 7., inner.y, 6., inner.h),
        scroll,
        (HEADER + body(r.w) + 2.0 - r.h).max(0.),
        p.accent(0.48),
    );
}

