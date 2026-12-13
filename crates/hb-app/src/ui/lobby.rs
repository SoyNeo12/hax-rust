use super::{
    anim,
    layout::{self, ChooseNickname},
    paint,
    screens::{self, Canvas},
    theme, Action, Focus, Screen, Shell,
};
use macroquad::prelude::*;

pub(super) fn draw(shell: &Shell, c: &mut Canvas) {
    c.ui.background();
    let mut l = ChooseNickname::new(c.width(), c.height(), screens::header_visible(shell));
    let reveal = 18. * (1. - shell.screen_alpha());
    for r in [&mut l.panel, &mut l.input, &mut l.field_box, &mut l.ok] {
        r.y += reveal;
    }
    let p = theme::get();
    let r = l.panel;
    c.ui.soft_shadow(
        r.x,
        r.y,
        r.w,
        r.h,
        20.,
        80.,
        30.,
        Color::new(0., 0., 0., 0.65),
    );
    c.ui.fill_linear_grad_round(r.x, r.y, r.w, r.h, 20., 165., p.PANEL_A, p.PANEL_B);
    c.ui.stroke_round(r.x, r.y, r.w, r.h, 20., 1., p.accent(0.28));
    let f = l.field_box;
    c.ui.fill_round(f.x, f.y, f.w, f.h, 10., p.accent(0.08));
    c.ui.stroke_round(f.x, f.y, f.w, f.h, 10., 1., p.accent(0.22));

    let r = l.input;
    let focused = shell.focus == Focus::Nickname;
    if focused {
        c.ui.fill_round(r.x - 3., r.y - 3., r.w + 6., r.h + 6., 15., p.accent(0.2));
    }
    c.ui.fill_round(r.x, r.y, r.w, r.h, 12., p.INPUT);
    c.ui.stroke_round(
        r.x,
        r.y,
        r.w,
        r.h,
        12.,
        1.,
        if focused { p.ACCENT } else { p.accent(0.32) },
    );

    let len = c.ui.width(&shell.nickname, 15., false);
    let tx = r.x + 17. - (len + 34. - r.w).max(0.);
    c.ui.clip(Rect::new(r.x + 12., r.y, (r.w - 24.).max(1.), r.h));
    c.ui.text(
        &shell.nickname,
        tx,
        paint::baseline(r.y, r.h, 15.),
        15.,
        p.TEXT_HEAD,
        false,
    );
    if focused {
        c.ui.caret(tx + len + 1., r.y + r.h * 0.25, r.h * 0.5, p.TEXT_HEAD);
    }
    c.ui.unclip();
    c.hit(r.x, r.y, r.w, r.h, Action::Focus(Focus::Nickname));

    let b = l.ok;
    let valid = layout::valid_nickname(&shell.nickname);
    let hover = valid && c.hovered(b.x, b.y, b.w, b.h);
    let y = if hover && !anim::reduced() && !is_mouse_button_down(MouseButton::Left) {
        b.y - 1.
    } else {
        b.y
    };
    let alpha = if valid { 1. } else { 0.5 };
    let top = if hover {
        screens::mix(p.BTN_HOVER_A, WHITE, 0.12)
    } else {
        p.BTN_HOVER_A
    };
    c.ui.fill_vgrad_round(
        b.x,
        y,
        b.w,
        b.h,
        12.,
        p.with_alpha(top, alpha),
        p.with_alpha(p.OK_B, alpha),
    );
    c.ui.stroke_round(b.x, y, b.w, b.h, 12., 1., p.accent(0.5 * alpha));
    c.ui.text_centered(
        "Ok",
        b.center().x,
        paint::baseline(y, b.h, 15.),
        15.,
        p.with_alpha(WHITE, alpha),
        true,
    );
    if valid {
        c.hit(b.x, b.y, b.w, b.h, Action::Goto(Screen::Rooms));
    }
}

