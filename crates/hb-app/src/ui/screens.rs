use macroquad::prelude::*;

use hb_core::Game;

use super::anim;
use super::countries;
use super::paint::{self, icon, Ui};
use super::settings_view::{self, CHAT_FONT_SIZES};
use super::{theme, Action, Dialog, Focus, ReplayPlayback, Screen, Shell};

pub struct Canvas<'a> {
    pub ui: &'a Ui,
    pub hits: &'a mut Vec<super::Hit>,
    pub mouse: (f32, f32),
    pub now: f32,
}

impl Canvas<'_> {
    pub fn width(&self) -> f32 {
        paint::layout_width()
    }

    pub fn height(&self) -> f32 {
        paint::layout_height()
    }

    pub(super) fn hovered(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.mouse.0 >= x && self.mouse.0 <= x + w && self.mouse.1 >= y && self.mouse.1 <= y + h
    }

    pub(super) fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, action: Action) {
        self.hits.push(super::Hit {
            rect: Rect::new(x, y, w, h),
            action,
            blocker: false,
            button: super::HitButton::Left,
        });
    }

    pub(super) fn wheel_area(&mut self, rect: Rect, area: super::WheelArea, max: usize) {
        self.hits.push(super::Hit {
            rect,
            action: Action::WheelRows(area, max),
            blocker: false,
            button: super::HitButton::Wheel,
        });
    }

    pub(super) fn hit_right(&mut self, x: f32, y: f32, w: f32, h: f32, action: Action) {
        self.hits.push(super::Hit {
            rect: Rect::new(x, y, w, h),
            action,
            blocker: false,
            button: super::HitButton::Right,
        });
    }

    pub(super) fn hit_drop(&mut self, x: f32, y: f32, w: f32, h: f32, action: Action) {
        self.hits.push(super::Hit {
            rect: Rect::new(x, y, w, h),
            action,
            blocker: false,
            button: super::HitButton::DragTarget,
        });
    }

    pub(super) fn hit_blocker(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.hits.push(super::Hit {
            rect: Rect::new(x, y, w, h),
            action: Action::Noop,
            blocker: true,
            button: super::HitButton::Left,
        });
    }

    pub(super) fn tooltip(&self, text: &str, anchor_x: f32, anchor_y: f32) {
        if text.is_empty() {
            return;
        }
        let size = 12.0;
        let pad_x = 8.0;
        let height = size + 10.0;
        let width = self.ui.width(text, size, false) + pad_x * 2.0;
        let x = (anchor_x - width / 2.0).clamp(4.0, (self.width() - width - 4.0).max(4.0));
        let y = anchor_y + 8.0;
        draw_rectangle(x, y, width, height, Color::new(0.05, 0.07, 0.08, 0.96));
        self.ui.text(
            text,
            x + pad_x,
            paint::baseline(y, height, size),
            size,
            theme::get().TEXT,
            false,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ButtonStyle {
    Blue,

    Flat,
    Red,
    Green,

    Ok,

    OkDisabled,
    Stop,
    Connect,
    Link,
    Disabled,
}

fn button_baseline(y: f32, size: f32) -> f32 {
    paint::baseline(y + 5.0, size, size)
}

const BUTTON_SIZE: f32 = paint::type_scale::BODY;
const BUTTON_RADIUS: f32 = paint::radius::CONTROL;
const PANEL_RADIUS: f32 = paint::radius::PANEL;

pub(super) fn density_scale(density: usize) -> f32 {
    match density {
        0 => 0.82,
        2 => 1.28,
        _ => 1.0,
    }
}

fn button_colors(style: ButtonStyle, hover: bool) -> (Color, Color) {
    let p = theme::get();
    let fill = match style {
        ButtonStyle::Blue | ButtonStyle::Flat => {
            mix(p.CHIP, p.TEXT_HEAD, if hover { 0.15 } else { 0.035 })
        }
        ButtonStyle::Ok => {
            if hover {
                p.ACCENT_BRIGHT
            } else {
                p.ACCENT
            }
        }
        ButtonStyle::Green => {
            if hover {
                p.GREEN_HOVER
            } else {
                p.GREEN_A
            }
        }
        ButtonStyle::Red | ButtonStyle::Stop => {
            if hover {
                p.STOP_HOVER
            } else {
                p.RED_A
            }
        }
        ButtonStyle::Connect => {
            if hover {
                p.CONNECT_HOVER
            } else {
                p.CONNECT
            }
        }
        ButtonStyle::Link => {
            if hover {
                p.LINK_BLUE_HOVER
            } else {
                p.LINK_BLUE
            }
        }
        ButtonStyle::Disabled | ButtonStyle::OkDisabled => {
            return (p.with_alpha(p.TEXT_DIM, 0.08), p.TEXT_DIM)
        }
    };
    (fill, theme::readable_on(fill))
}

pub(super) fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

pub(super) fn paint_button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    style: ButtonStyle,
    hover: bool,
) -> (Color, f32) {
    let (idle, fg) = button_colors(style, false);
    if matches!(style, ButtonStyle::Disabled | ButtonStyle::OkDisabled) {
        c.ui.fill_round(x, y, w, h, BUTTON_RADIUS, idle);
        return (fg, 0.0);
    }
    let t = anim::toggle(anim::rect_key("button", x, y, w), hover);
    let pressed = hover && is_mouse_button_down(MouseButton::Left);
    let dy = if pressed {
        1.0
    } else if anim::reduced() {
        0.0
    } else {
        -t
    };
    let mut fill = mix(idle, button_colors(style, true).0, t);
    if pressed {
        fill = mix(fill, BLACK, 0.08);
    }
    c.ui.fill_round(x, y + dy, w, h, BUTTON_RADIUS, fill);
    if style != ButtonStyle::Flat {
        c.ui.stroke_round(
            x,
            y + dy,
            w,
            h,
            BUTTON_RADIUS,
            1.0,
            theme::get().with_alpha(fg, 0.09 + 0.15 * t),
        );
    }
    (theme::readable_on(fill), dy)
}

pub(super) fn button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    style: ButtonStyle,
    action: Action,
) -> Rect {
    let disabled = matches!(style, ButtonStyle::Disabled | ButtonStyle::OkDisabled);
    let hover = c.hovered(x, y, w, h) && !disabled;
    let (fg, dy) = paint_button(c, x, y, w, h, style, hover);

    let ok_metrics = matches!(style, ButtonStyle::Ok | ButtonStyle::OkDisabled);
    let size = if ok_metrics { 15.0 } else { BUTTON_SIZE };
    let baseline = paint::baseline(y + dy, h, size);
    c.ui.text_semibold(
        label,
        x + w / 2.0 - c.ui.width_semibold(label, size) / 2.0,
        baseline,
        size,
        fg,
    );
    if !disabled {
        c.hit(x, y, w, h, action);
    }
    Rect::new(x, y, w, h)
}

fn icon_only_button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    pad: f32,
    glyph: char,
    action: Action,
) {
    let hover = c.hovered(x, y, w, h);
    let (fg, dy) = paint_button(c, x, y, w, h, ButtonStyle::Blue, hover);
    let baseline = button_baseline(y + dy, BUTTON_SIZE);
    c.ui.icon(glyph, x + pad, baseline, BUTTON_SIZE, fg);
    c.hit(x, y, w, h, action);
}

fn icon_label_button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    glyph: char,
    label: &str,
    style: ButtonStyle,
    action: Action,
) {
    let hover = c.hovered(x, y, w, h) && style != ButtonStyle::Disabled;
    let (fg, dy) = paint_button(c, x, y, w, h, style, hover);
    let size = BUTTON_SIZE;
    let baseline = button_baseline(y + dy, size);

    let label_w = c.ui.width_semibold(label, size);
    let group_w = size + size * 0.2 + label_w;
    let gx = x + (w - group_w) / 2.0;
    c.ui.icon(glyph, gx, baseline, size, fg);
    c.ui.text_semibold(label, gx + size + size * 0.2, baseline, size, fg);
    if style != ButtonStyle::Disabled {
        c.hit(x, y, w, h, action);
    }
}

pub(super) fn surface(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    top: Color,
    bottom: Color,
) {
    surface_angle(c, x, y, w, h, radius, 165.0, top, bottom);
}

pub(super) fn surface_angle(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    angle: f32,
    top: Color,
    bottom: Color,
) {
    c.ui.soft_shadow(
        x,
        y,
        w,
        h,
        radius,
        36.0,
        14.0,
        Color::new(0.0, 0.0, 0.0, 0.32),
    );
    if super::glass::enabled() {
        c.ui.glass_round(
            x,
            y,
            w,
            h,
            radius,
            top,
            Color::new(1.0, 1.0, 1.0, 0.09),
        );
    } else {
        c.ui.fill_linear_grad_round(x, y, w, h, radius, angle, top, bottom);
        c.ui.stroke_round(x, y, w, h, radius, 1.0, Color::new(1.0, 1.0, 1.0, 0.07));
    }
}

fn panel(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    surface(
        c,
        x,
        y,
        w,
        h,
        PANEL_RADIUS,
        theme::get().PANEL_A,
        theme::get().PANEL_B,
    );
}

fn title(c: &mut Canvas, x: f32, y: f32, w: f32, text: &str) {
    let p = theme::get();
    let size = paint::type_scale::H2;
    c.ui.fill_round(x, y + 7.0, 3.0, 16.0, 1.5, p.ACCENT);
    c.ui.text(
        &c.ui.truncate(text, w - 14.0, size, true),
        x + 12.0,
        paint::baseline(y, 30.0, size),
        size,
        p.TEXT_HEAD,
        true,
    );
    c.ui.fill_rect(x, y + 34.0, w, 1.0, p.with_alpha(p.TEXT_HEAD, 0.09));
}

fn title_in_dialog(c: &mut Canvas, x: f32, y: f32, w: f32, text: &str) {
    title(c, x + 10.0, y + 10.0, w - 20.0, text);
}

const TITLE_BLOCK: f32 = 34.0 + 20.0;

fn label_input(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: &str,
    focus: Focus,
) -> Rect {
    label_input_w(c, x, y, w, None, label, value, focus)
}

#[allow(clippy::too_many_arguments)]
fn label_input_w(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label_w: Option<f32>,
    label: &str,
    value: &str,
    focus: Focus,
) -> Rect {

    let h = 28.0;
    let label_width = label_w.unwrap_or_else(|| c.ui.width(label, 14.0, false));
    c.ui.text(
        label,
        x + 4.0,
        paint::baseline(y + 4.0, h - 8.0, 14.0),
        14.0,
        theme::get().TEXT_SOFT,
        false,
    );
    let input_x = x + 4.0 + label_width + 10.0;
    let input_w = (x + w - 4.0 - input_x).max(10.0);
    let input_y = y + 4.0;
    let input_h = 20.0;
    let focused = super::text_edit::active_field() == super::text_edit::Field::from_focus(focus)
        && super::text_edit::Field::from_focus(focus).is_some();
    let hover = c.hovered(input_x, input_y, input_w, input_h);
    c.ui.fill_round(
        input_x,
        input_y,
        input_w,
        input_h,
        paint::radius::CONTROL,
        theme::get().INPUT,
    );
    c.ui.stroke_round(
        input_x,
        input_y,
        input_w,
        input_h,
        paint::radius::CONTROL,
        if focused { 1.5 } else { 1.0 },
        if focused {
            theme::get().ACCENT
        } else if hover {
            theme::get().accent(0.45)
        } else {
            Color::new(1.0, 1.0, 1.0, 0.09)
        },
    );
    let rect = Rect::new(input_x, input_y, input_w, input_h);
    if let Some(field) = super::text_edit::Field::from_focus(focus) {
        super::text_edit::draw(
            c.ui,
            field,
            rect,
            value,
            field.font_size(),
            field.padding(),
            None,
            theme::get().TEXT,
            focused,
        );
    } else {
        c.ui.text(
            value,
            input_x + 10.,
            paint::baseline(input_y, input_h, 14.),
            14.,
            if value.is_empty() {
                theme::get().TEXT_DIM
            } else {
                theme::get().TEXT
            },
            false,
        );
    }
    c.hit(input_x, input_y, input_w, input_h, Action::Focus(focus));
    rect
}

#[allow(clippy::too_many_arguments)]
fn label_select_w(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label_w: Option<f32>,
    label: &str,
    options: &[String],
    selected: usize,
    actions: Vec<Action>,
) {
    let h = 28.0;
    c.ui.text(
        label,
        x + 4.0,
        paint::baseline(y + 4.0, h - 8.0, 14.0),
        14.0,
        theme::get().TEXT_SOFT,
        false,
    );
    let label_width = label_w.unwrap_or_else(|| c.ui.width(label, 14.0, false));
    let select_x = x + 4.0 + label_width + 10.0;
    let select_w = (x + w - 4.0 - select_x).max(10.0);
    let select_y = y + 4.0;
    let select_h = 20.0;
    let hover = c.hovered(select_x, select_y, select_w, select_h);
    c.ui.fill_round(
        select_x,
        select_y,
        select_w,
        select_h,
        paint::radius::CONTROL,
        theme::get().INPUT,
    );
    c.ui.stroke_round(
        select_x,
        select_y,
        select_w,
        select_h,
        paint::radius::CONTROL,
        1.0,
        if hover {
            theme::get().accent(0.45)
        } else {
            Color::new(1.0, 1.0, 1.0, 0.09)
        },
    );
    c.ui.text(
        options.get(selected).map(String::as_str).unwrap_or(""),
        select_x + 5.0,
        paint::baseline(select_y, select_h, 14.0),
        14.0,
        theme::get().TEXT_MID,
        false,
    );
    let caret_x = select_x + select_w - 14.0;
    let caret_y = select_y + select_h / 2.0;
    c.ui.fill_triangle(
        (caret_x, caret_y - 2.0),
        (caret_x + 8.0, caret_y - 2.0),
        (caret_x + 4.0, caret_y + 3.0),
        theme::get().ACCENT,
    );
    c.hit(
        select_x,
        select_y,
        select_w,
        select_h,
        Action::OpenSelect {
            options: options.to_vec(),
            actions,
            selected,
        },
    );
}

pub fn header_visible(shell: &Shell) -> bool {
    !shell.header_hidden && !matches!(shell.screen, Screen::Loader | Screen::Room | Screen::Game)
}

pub(super) fn spaced_label(
    c: &mut Canvas,
    text: &str,
    x: f32,
    baseline: f32,
    size: f32,
    spacing: f32,
    color: Color,
) -> f32 {
    let mut cursor = x;
    for glyph in text.chars() {
        let mut buf = [0; 4];
        let glyph = glyph.encode_utf8(&mut buf);
        cursor += c.ui.text(glyph, cursor, baseline, size, color, true) + spacing;
    }
    cursor - x
}

pub(super) fn music_in_header(shell: &Shell, c: &Canvas) -> bool {
    c.width() < 1100.0 && header_visible(shell) && shell.replay.is_none()
}

pub fn header_offset(shell: &Shell) -> f32 {
    if header_visible(shell) {
        26.0
    } else {
        0.0
    }
}

pub fn header(shell: &Shell, c: &mut Canvas) {
    let p = theme::get();
    let w = c.width();
    if !header_visible(shell) {
        let hover = c.hovered(10., 10., 32., 30.);
        let (ink, dy) = paint_button(c, 10., 10., 32., 30., ButtonStyle::Blue, hover);
        c.ui.line(20., 23. + dy, 26., 28. + dy, 1.5, ink);
        c.ui.line(26., 28. + dy, 32., 23. + dy, 1.5, ink);
        c.hit(10., 10., 32., 30., Action::ToggleHeader);
        return;
    }
    let h = 50.0;
    c.ui.header_gradient(h);
    c.ui.fill_rect(0., h - 1., w, 1., p.with_alpha(p.TEXT_HEAD, 0.12));

    let compact = w < 420.;
    let (pad, face, gap, fs) = if compact {
        (8., 24., 5., 14.)
    } else {
        (16., 26., 10., 17.)
    };
    c.ui.panda_face(pad + face / 2., h / 2., face, 1.);
    let name_x = pad + face + gap;
    let brand_right = name_x
        + spaced_label(
            c,
            "PANDA",
            name_x,
            paint::baseline(0., h, fs),
            fs,
            0.5,
            p.TEXT_HEAD,
        );

    let dock_music = music_in_header(shell, c);
    let step = if compact { 34. } else { 37. };
    let toggle = w - if compact { 38. } else { 43. };
    let dx = toggle - step;
    let mx = dx - step;
    let right = (if dock_music { mx } else { dx }) - if compact { 4. } else { 12. };
    let lw = (right - brand_right - gap).clamp(1., 360.);
    let lx = right - lw;
    let ly = 9.;
    let lh = 32.;
    let link_glyph = lw >= 152.;
    let go_w = if link_glyph { 34. } else { 26. };
    let gx = right - go_w - 4.;
    let invalid = shell.header_link_error.is_some_and(|t| c.now < t);
    let focus = super::text_edit::active_field()
        == super::text_edit::Field::from_focus(Focus::HeaderLink);
    c.ui.fill_round(lx, ly, lw, lh, 8., p.INPUT);
    c.ui.stroke_round(
        lx,
        ly,
        lw,
        lh,
        8.,
        1.,
        if invalid {
            p.TEAM_RED_TEXT
        } else if focus {
            p.FOCUS
        } else {
            p.with_alpha(p.TEXT_HEAD, 0.17)
        },
    );
    let tx = if link_glyph {
        c.ui.icon(
            icon::LINK,
            lx + 9.,
            paint::baseline(ly, lh, 13.),
            13.,
            p.TEXT_DIM,
        );
        lx + 29.
    } else {
        lx + 8.
    };
    let placeholder = if invalid {
        "Link inválido"
    } else if shell.header_enter_until.is_some_and(|t| c.now < t) {
        "Entrando…"
    } else {
        "Link de sala"
    };
    let ink = if invalid {
        p.TEAM_RED_TEXT
    } else {
        p.TEXT_HEAD
    };
    super::text_edit::draw(
        c.ui,
        super::text_edit::Field::HeaderLink,
        Rect::new(tx, ly, (gx - tx - 6.).max(1.), lh),
        &shell.header_link,
        13.,
        2.,
        Some(placeholder),
        ink,
        focus,
    );
    c.hit(
        lx,
        ly,
        (gx - lx).max(0.),
        lh,
        Action::Focus(Focus::HeaderLink),
    );
    let over = c.hovered(gx, ly + 3., go_w, lh - 6.);
    let t = anim::toggle(anim::key("header-go"), over);
    c.ui.fill_round(gx, ly + 3., go_w, lh - 6., 6., p.accent(0.16 + 0.16 * t));
    c.ui.text_centered(
        "Ir",
        gx + go_w / 2.,
        paint::baseline(ly, lh, 12.),
        12.,
        p.ACCENT_BRIGHT,
        true,
    );
    c.hit(gx, ly + 3., go_w, lh - 6., Action::HeaderGo);
    if dock_music {
        let over = c.hovered(mx, 9., 32., 32.);
        let (ink, dy) = paint_button(c, mx, 9., 32., 32., ButtonStyle::Flat, over);
        let ink = if shell.music.visible {
            p.ACCENT_BRIGHT
        } else {
            ink
        };
        super::music_view::music_note(c, mx + 16., 25. + dy, 19., ink);
        c.hit(
            mx,
            9.,
            32.,
            32.,
            Action::Music(super::MusicUiAction::ToggleOpen),
        );
        if over {
            c.tooltip("Música", mx + 16., 40.);
        }
    }
    let hover = c.hovered(dx, 9., 32., 32.);
    let (ink, dy) = paint_button(c, dx, 9., 32., 32., ButtonStyle::Flat, hover);
    c.ui.discord(dx + 16., 25. + dy, 16., ink);
    c.hit(
        dx,
        9.,
        32.,
        32.,
        Action::OpenUrl("https://discord.gg/Wxqsu9vghd".into()),
    );
    let over = c.hovered(toggle, 9., 32., 32.);
    let (ink, dy) = paint_button(c, toggle, 9., 32., 32., ButtonStyle::Flat, over);
    c.ui.line(toggle + 10., 27. + dy, toggle + 16., 22. + dy, 1.6, ink);
    c.ui.line(toggle + 16., 22. + dy, toggle + 22., 27. + dy, 1.6, ink);
    c.hit(toggle, 9., 32., 32., Action::ToggleHeader);
    if hover {
        c.tooltip("Server de Discord", dx + 16., 40.);
    }
    if over {
        c.tooltip("Ocultar header", toggle + 16., 40.);
    }
}

pub fn loader(c: &mut Canvas, alpha: f32) {
    c.hit_blocker(0., 0., c.width(), c.height());
    let p = theme::get();
    let tint = |color: Color| theme::with_alpha(color, alpha.clamp(0., 1.) * color.a);
    let cx = c.width() * 0.5;
    let cy = c.height() * 0.5;
    c.ui.fill_vgrad3(
        0.,
        0.,
        c.width(),
        c.height(),
        tint(p.BODY_A),
        tint(p.BODY_B),
        tint(p.BODY_C),
    );
    c.ui.panda_face(cx, cy - 25., 66., tint(WHITE).a);
    c.ui.text_centered("PANDA HB", cx, cy + 35., 19., tint(p.TEXT_HEAD), true);
    c.ui.fill_round(cx - 56., cy + 53., 112., 3., 1.5, tint(p.accent(0.22)));
    let slide = if anim::reduced() {
        0.5
    } else {
        (1.0 - (c.now * 7.0).cos()) * 0.5
    };
    c.ui.fill_round(
        cx - 56. + slide * 77.,
        cy + 53.,
        35.,
        3.,
        1.5,
        tint(p.ACCENT),
    );
}

pub fn unsupported(c: &mut Canvas) {
    c.ui.background();
    let width = c.width();
    let height = c.height();
    let w = 400.0;
    let h = 300.0;
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0;
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Unsupported Browser");

    let tx = x + 10.0;
    let _tw = w - 20.0;
    let mut ty = y + 10.0 + TITLE_BLOCK;
    let lines = [
        "Sorry! Your browser doesn't yet implement some features which are",
        "required for HaxBall to work.",
    ];
    for line in lines {
        c.ui.text(
            line,
            tx,
            paint::baseline(ty, 19.6, 14.0),
            14.0,
            theme::get().TEXT,
            false,
        );
        ty += 19.6;
    }
    ty += 10.0;
    c.ui.text(
        "The missing features are:",
        tx,
        paint::baseline(ty, 19.6, 14.0),
        14.0,
        theme::get().TEXT,
        false,
    );
    ty += 20.0;
    c.ui.text(
        "Recommended browsers:",
        tx,
        paint::baseline(ty, 20.0, 15.4),
        15.4,
        theme::get().TEXT,
        true,
    );
    ty += 22.0;
    for (name, color) in [
        ("Firefox", Color::new(0.9, 0.35, 0.1, 1.0)),
        ("Chrome", Color::new(0.2, 0.55, 0.9, 1.0)),
        ("Opera", Color::new(0.85, 0.1, 0.2, 1.0)),
    ] {
        c.ui.fill_round(tx, ty + 2.0, 12.0, 12.0, 6.0, color);
        c.ui.text(
            name,
            tx + 18.0,
            paint::baseline(ty, 16.0, 14.0),
            14.0,
            theme::get().LINK_BLUE,
            false,
        );
        ty += 18.0;
    }

    let bw = c.ui.width_semibold("Ok", 15.0) + 30.0;
    button(
        c,
        x + w / 2.0 - bw / 2.0,
        y + h - 35.0,
        bw,
        25.0,
        "Ok",
        ButtonStyle::Blue,
        Action::Goto(Screen::Home),
    );
}

pub fn create_room(shell: &Shell, c: &mut Canvas) {
    c.ui.background();
    let width = c.width();
    let height = c.height();
    let w = 350.0_f32.min(width - 20.0);

    let h = 223.0_f32.min(height - 20.0);
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + header_offset(shell) + anim::enter("create", 14.0);
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Create room");

    let ix = x + 10.0;
    let iw = w - 20.0;
    let mut iy = y + 10.0 + TITLE_BLOCK;
    label_input_w(
        c,
        ix,
        iy,
        iw,
        Some(100.0),
        "Room name:",
        &shell.create.name,
        Focus::CreateName,
    );
    iy += 31.0;
    label_input_w(
        c,
        ix,
        iy,
        iw,
        Some(100.0),
        "Password:",
        &shell.create.password,
        Focus::CreatePass,
    );
    iy += 31.0;
    let player_counts: Vec<String> = (2..=super::MAX_ROOM_PLAYERS)
        .map(|value| value.to_string())
        .collect();
    label_select_w(
        c,
        ix,
        iy,
        iw,
        Some(100.0),
        "Max players:",
        &player_counts,
        shell.create.max_players.clamp(2, super::MAX_ROOM_PLAYERS) - 2,
        (2..=super::MAX_ROOM_PLAYERS)
            .map(Action::CreateMaxPlayers)
            .collect(),
    );
    iy += 31.0;
    button(
        c,
        ix,
        iy,
        iw,
        25.0,
        &format!(
            "Show in room list: {}",
            if shell.create.unlisted { "No" } else { "Yes" }
        ),
        ButtonStyle::Blue,
        Action::ToggleUnlisted,
    );
    iy += 31.0;

    let half = (iw - 6.0) / 2.0;
    button(
        c,
        ix,
        iy,
        half,
        25.0,
        "Cancel",
        ButtonStyle::Blue,
        Action::CancelCreateRoom,
    );
    let style = if shell.create.name.trim().is_empty() {
        ButtonStyle::Disabled
    } else {
        ButtonStyle::Blue
    };
    button(
        c,
        ix + half + 6.0,
        iy,
        half,
        25.0,
        "Create",
        style,
        Action::ConfirmCreateRoom,
    );
}

pub fn room_password(shell: &Shell, c: &mut Canvas) {
    c.ui.background();
    let width = c.width();
    let height = c.height();
    let w = 300.0;

    let h = 130.0;
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + header_offset(shell);
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Password required");

    let ix = x + 10.0;
    let iw = w - 20.0;
    label_input(
        c,
        ix,
        y + 64.0,
        iw,
        "Password:",
        &shell.room_password,
        Focus::RoomPassword,
    );

    let half = (iw - 6.0) / 2.0;
    button(
        c,
        ix,
        y + h - 35.0,
        half,
        25.0,
        "Cancel",
        ButtonStyle::Blue,
        Action::Goto(Screen::Rooms),
    );
    button(
        c,
        ix + half + 6.0,
        y + h - 35.0,
        half,
        25.0,
        "Ok",
        ButtonStyle::Blue,
        Action::RoomPasswordConfirm,
    );
}

pub fn connecting(shell: &Shell, c: &mut Canvas) {
    c.ui.background();
    let width = c.width();
    let height = c.height();
    let w = 300.0;
    let h = 300.0;
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + header_offset(shell);
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Connecting");

    let lx = x + 10.0;
    let lw = w - 20.0;
    let mut ly = y + 10.0 + TITLE_BLOCK;
    for line in &shell.connecting_log {
        c.ui.text(
            &c.ui.truncate(line, lw, 14.0, false),
            lx,
            paint::baseline(ly, 19.6, 14.0),
            14.0,
            theme::get().TEXT,
            false,
        );
        ly += 19.6;
    }

    let bw = c.ui.width_semibold("Cancel", 15.0) + 30.0;
    button(
        c,
        x + w - 10.0 - bw,
        y + h - 35.0,
        bw,
        25.0,
        "Cancel",
        ButtonStyle::Connect,
        Action::Goto(Screen::Rooms),
    );
}

pub fn disconnected(shell: &Shell, c: &mut Canvas) {
    c.ui.background();
    let width = c.width();
    let height = c.height();
    let w = 300.0;
    let lines = wrap(&shell.disconnected_reason, w - 20.0, 14.0);

    let h = 10.0 + 34.0 + 20.0 + lines.len() as f32 * 19.6 + 20.0 + 10.0 + 25.0 + 10.0;
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + header_offset(shell);
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Disconnected");

    let ix = x + 10.0;
    let iw = w - 20.0;
    let mut ty = y + 10.0 + TITLE_BLOCK;
    for line in &lines {
        c.ui.text(
            line,
            ix,
            paint::baseline(ty, 19.6, 14.0),
            14.0,
            theme::get().TEXT,
            false,
        );
        ty += 19.6;
    }

    let by = ty + 20.0 + 10.0;
    let retry = shell.pending_join_code.is_some();
    let half = if shell.finished_replay.is_some() || retry {
        (iw - 6.) / 2.
    } else {
        iw
    };
    button(
        c,
        ix,
        by,
        half,
        25.0,
        "Ok",
        ButtonStyle::Blue,
        Action::DisconnectedOk,
    );
    if shell.finished_replay.is_some() {
        button(
            c,
            ix + half + 6.0,
            by,
            half,
            25.0,
            "Save replay",
            ButtonStyle::Blue,
            Action::SaveDisconnectedReplay,
        );
    } else if retry {
        button(
            c,
            ix + half + 6.,
            by,
            half,
            25.,
            "Reintentar",
            ButtonStyle::Blue,
            Action::RetryRoomEntry,
        );
    }
}

pub fn game(shell: &mut Shell, c: &mut Canvas) {
    let chat = shell.camera_chat_height();
    if let Some(confirmed) = shell.game.as_ref() {
        let game = shell.live.projected.as_ref().unwrap_or(confirmed);
        shell.match_view.draw(
            c.ui,
            game,
            confirmed,
            &shell.settings,
            shell.local,
            chat.into(),
            shell.render_dt,
            shell.replay_export.busy,
        );
        if game.is_running() {
            draw_score_bar(c, confirmed);
        }
    } else {
        c.ui.background();
        return;
    }
    draw_game_buttons(c, shell);
    if shell.replay.is_none() {
        draw_chat(c, shell);
    } else if shell.screen != Screen::Room {
        replay_overlay(shell, c);
    }
    if shell.show_fps {
        draw_stats(c, shell);
    }
}

pub(super) fn room_overlay(shell: &mut Shell, c: &mut Canvas) {
    if shell.replay.is_none() {
        draw_chat(c, shell);
    }
    if shell.show_fps {
        draw_stats(c, shell);
    }
}

pub(super) fn replay_overlay(shell: &mut Shell, c: &mut Canvas) {
    if let Some(p) = &shell.replay {
        draw_replay_controls(c, p);
        draw_chat(c, shell);
    }
}

fn draw_score_bar(c: &mut Canvas, game: &Game) {
    let p = theme::get();
    let w = 264.;
    let h = 42.;

    let x = ((c.width() - w) / 2.).max(4.);
    let y = if c.width() < 705. { 51. } else { 10. };
    c.ui.fill_linear_grad_round(
        x,
        y,
        w,
        h,
        12.,
        180.,
        p.strong(0.97),
        p.with_alpha(p.PANEL_B, 0.96),
    );
    c.ui.stroke_round(x, y, w, h, 12., 1., p.accent(0.32));
    c.ui.fill_round(
        x + 10.,
        y + 3.,
        w - 20.,
        1.,
        0.5,
        p.with_alpha(p.TEXT_HEAD, 0.08),
    );
    for (offset, label, score, color) in [
        (0., "RED", game.score_red, p.TEAM_RED_TEXT),
        (72., "BLUE", game.score_blue, p.TEAM_BLUE_TEXT),
    ] {
        let bx = x + offset;
        c.ui.fill_round(bx + 8., y + 7., 4., h - 14., 2., color);
        c.ui.text(
            label,
            bx + 18.,
            paint::baseline(y, h, 10.),
            10.,
            color,
            true,
        );
        c.ui.text_centered(
            &score.to_string(),
            bx + 58.,
            paint::baseline(y, h, 21.),
            21.,
            p.TEXT_HEAD,
            true,
        );
    }
    c.ui.fill_rect(
        x + 144.,
        y + 9.,
        1.,
        h - 18.,
        p.with_alpha(p.TEXT_HEAD, 0.18),
    );
    let elapsed = game.time.max(0.0) as i64;
    let limit = game.time_limit_minutes as i64 * 60;
    let overtime = limit != 0 && game.time >= limit as f64;
    let warn = limit != 0 && !overtime && elapsed > limit - 30;
    let ink = if warn && (anim::reduced() || (c.now / 0.3) as i32 % 2 == 0) {
        p.TEAM_RED_TEXT
    } else {
        p.TEXT_HEAD
    };
    if overtime {
        let ot = (game.time - limit as f64).max(0.0) as i64;
        let bx = x + 154.;
        c.ui.fill_round(bx, y + 15., 24., 12., 4., p.with_alpha(p.TEAM_RED_TEXT, 0.22));
        c.ui.text_centered(
            "OT",
            bx + 12.,
            paint::baseline(y + 15., 12., 9.),
            9.,
            p.TEAM_RED_TEXT,
            true,
        );
        let clock = format!("+{:02}:{:02}", ot / 60, ot % 60);
        c.ui.text_centered(
            &clock,
            x + 218.,
            paint::baseline(y, h, 16.),
            16.,
            ink,
            true,
        );
    } else {
        let clock = format!("{:02}:{:02}", elapsed / 60, elapsed % 60);
        c.ui.text_centered(
            &clock,
            x + 204.,
            paint::baseline(y, h, 18.),
            18.,
            ink,
            true,
        );
    }
}

fn draw_game_buttons(c: &mut Canvas, shell: &mut Shell) {
    let width = c.width();
    let menu_label = "Menu";

    let size = BUTTON_SIZE;
    let pad = 15.0;
    let menu_w = pad + size + 3.0 + c.ui.width_semibold(menu_label, size) + pad;
    let sound_w = pad + size + pad;
    let plugins_w = sound_w;
    let settings_w = sound_w;
    let total = 6.0 + plugins_w + 4.0 + sound_w + 4.0 + menu_w + 4.0 + settings_w + 6.0;
    let x = width - total - 8.0;
    c.ui.fill_round(x, 8.0, total, 35.0, 9.0, theme::get().strong(0.94));
    let y = 12.0;
    let mut bx = x + 6.0;

    let plugins_hover = c.hovered(bx, y, plugins_w, 27.0);
    let (plugins_fg, plugins_dy) =
        paint_button(c, bx, y, plugins_w, 27.0, ButtonStyle::Flat, plugins_hover);
    c.ui.puzzle(
        bx + plugins_w / 2.0,
        y + plugins_dy + 27.0 / 2.0,
        (size * 1.15).round(),
        plugins_fg,
    );
    c.hit(bx, y, plugins_w, 27.0, Action::OpenPlugins);
    bx += plugins_w + 4.0;

    let effective = if shell.sound_on { shell.volume } else { 0.0 };
    let sound_icon = if effective <= 0.0 {
        icon::VOLUME_OFF
    } else if effective <= 0.5 {
        icon::VOLUME_DOWN
    } else {
        icon::VOLUME_UP
    };
    let popup_w = 30.0;
    let popup_h = 120.0;
    let popup_x = bx + sound_w / 2.0 - popup_w / 2.0;
    let popup_y = y + 27.0;
    let bar_x = popup_x + 10.0;
    let bar_y = popup_y + 10.0;
    let bar_w = 10.0;
    let bar_h = 100.0;
    let popup_hover = c.hovered(popup_x, popup_y, popup_w, popup_h);
    let show_slider = c.hovered(bx, y, sound_w, 27.0) || popup_hover || shell.volume_drag;

    let sound_hover = c.hovered(bx, y, sound_w, 27.0);
    let (fg, dy) = paint_button(c, bx, y, sound_w, 27.0, ButtonStyle::Flat, sound_hover);
    let baseline = button_baseline(y + dy, size);
    c.ui.icon(sound_icon, bx + pad, baseline, size, fg);
    c.hit(bx, y, sound_w, 27.0, Action::ToggleSound);

    if show_slider {
        surface(
            c,
            popup_x,
            popup_y,
            popup_w,
            popup_h,
            10.0,
            theme::get().PANEL_A,
            theme::get().PANEL_DARK,
        );

        c.ui.fill_round(
            bar_x,
            bar_y,
            bar_w,
            bar_h,
            10.0,
            Color::new(
                0x59 as f32 / 255.0,
                0x71 as f32 / 255.0,
                0x7f as f32 / 255.0,
                1.0,
            ),
        );

        let fill_h = shell.volume.clamp(0.0, 1.0) * bar_h;
        if fill_h > 0.0 {
            let fill_top = bar_y + bar_h - fill_h;
            let fill = if popup_hover {
                theme::get().ACCENT
            } else {
                theme::get().accent(0.78)
            };
            c.ui.fill_round(bar_x, fill_top, bar_w, fill_h, 10.0, fill);
        }

        let volume = (1.0 - (c.mouse.1 - bar_y) / bar_h).clamp(0.0, 1.0);
        c.hit(bar_x, bar_y, bar_w, bar_h, Action::SetVolume(volume));
        shell.volume_bar = Some(Rect::new(bar_x, bar_y, bar_w, bar_h));
    } else {
        shell.volume_bar = None;
    }
    bx += sound_w + 4.0;

    let hover = c.hovered(bx, y, menu_w, 27.0);
    let (fg, dy) = paint_button(c, bx, y, menu_w, 27.0, ButtonStyle::Flat, hover);
    let baseline = button_baseline(y + dy, size);
    c.ui.icon(icon::MENU, bx + pad, baseline, size, fg);
    c.ui.text_semibold(menu_label, bx + pad + size + 3.0, baseline, size, fg);
    c.hit(bx, y, menu_w, 27.0, Action::ToggleRoomMenu);
    bx += menu_w + 4.0;

    let settings_hover = c.hovered(bx, y, settings_w, 27.0);
    let (fg, settings_dy) = paint_button(
        c,
        bx,
        y,
        settings_w,
        27.0,
        ButtonStyle::Flat,
        settings_hover,
    );
    c.ui.icon(
        icon::COG,
        bx + pad,
        button_baseline(y + settings_dy, size),
        size,
        fg,
    );
    c.hit(
        bx,
        y,
        settings_w,
        27.0,
        Action::OpenDialog(Dialog::Settings),
    );
}

fn readable_chat_color(color: Color) -> Color {
    let luminance = 0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b;
    if luminance >= 0.38 {
        return color;
    }
    let mix = (0.38 - luminance) / 0.38 * 0.72;
    Color::new(
        color.r + (1.0 - color.r) * mix,
        color.g + (1.0 - color.g) * mix,
        color.b + (1.0 - color.b) * mix,
        color.a,
    )
}

fn draw_chat(c: &mut Canvas, shell: &mut Shell) {
    draw_chat_pointer(
        c,
        shell,
        is_mouse_button_pressed(MouseButton::Left),
        is_mouse_button_down(MouseButton::Left),
    )
}
fn draw_chat_pointer(c: &mut Canvas, shell: &mut Shell, pressed: bool, down: bool) {
    let width = c.width();
    let height = c.height();
    let replayer = shell.replay.is_some();
    if shell.match_chat_height() == 0. {
        return;
    }

    let (chat_w, chat_h, x, y) = if replayer {
        let vw = width / 100.0;
        let card_w = (vw * 48.0).min(600.0);
        let chat_w = (vw * 38.0).min(460.0);
        let group = card_w + 22.0 + chat_w;
        let left = width / 2.0 - group / 2.0;
        (
            chat_w,
            shell.match_chat_height(),
            width - left - chat_w,
            height - 14.0 - shell.match_chat_height(),
        )
    } else {
        let chat_w = 800.0_f32.min(width - 10.0);
        {
            let chat_h = if shell.screen == Screen::Room {
                super::room_panel::chat_reserve(height, shell.match_chat_height())
            } else {
                shell.match_chat_height().min((height - 35.).max(1.))
            };
            if chat_h <= 0. {
                return;
            }
            (chat_w, chat_h, (width - chat_w) / 2.0, height - chat_h)
        }
    };

    let chat_alpha = shell.settings.chat_opacity as f32 / 100.0;
    c.ui.fill_round4(
        x,
        y,
        chat_w,
        chat_h,
        [12.0, 12.0, 0.0, 0.0],
        theme::get().strong(chat_alpha),
    );
    c.ui.fill_round(
        x + 12.0,
        y,
        (chat_w - 24.0).max(0.0),
        1.0,
        0.5,
        theme::get().accent(0.16),
    );

    c.ui.fill_round(
        x + chat_w / 2.0 - 10.0,
        y,
        20.0,
        5.0,
        2.5,
        Color::new(1.0, 1.0, 1.0, 0.2),
    );

    if !replayer {
        c.hit(x + chat_w / 2. - 16., y, 32., 7., Action::ChatResize);
    }
    let input_h = if replayer { 0.0 } else { 26.0 };
    let input_gap = if replayer { 0.0 } else { 5.0 };
    let log_x = x + 10.0;
    let panel_pad = if shell.settings.chat_compact { 2. } else { 5. };
    let log_top = y + panel_pad + 5.;
    let log_bottom = y + chat_h - panel_pad - input_h - input_gap;
    let log_h = (log_bottom - log_top).max(0.);
    let log_w = (chat_w - 20.).max(1.);
    const BAR: f32 = 5.;
    let metrics = super::chat_log::Metrics {
        width: (log_w - BAR).max(1.),

        font: CHAT_FONT_SIZES[shell.settings.chat_size.min(CHAT_FONT_SIZES.len() - 1)],
        density: shell.settings.density,
        compact: shell.settings.chat_compact,
    };
    shell
        .chat
        .layout(metrics, log_h, |s, b| c.ui.chat_width(s, metrics.font, b));
    c.hit(log_x, log_top, log_w, log_h, Action::ChatLog);
    c.ui.clip(Rect::new(log_x, log_top, metrics.width, log_h));
    let mut bottom = log_bottom + shell.chat.offset() - metrics.end_margin();
    let mut nearest = None;
    let picking =
        shell.chat.selecting || (pressed && c.hovered(log_x, log_top, metrics.width, log_h));
    let my = c.mouse.1.clamp(log_top, log_bottom.max(log_top));
    let mut closest = f32::INFINITY;
    for (index, line) in shell.chat().iter().enumerate().rev() {
        if bottom <= log_top {
            break;
        }
        let top = bottom - line.height();
        if top < log_bottom {
            let announcement = matches!(line.kind, super::chat::Kind::Announcement(_));
            if announcement {
                c.ui.fill_rect(log_x, top, 3., line.height(), theme::get().RED_A);
            }
            let row_top = top + metrics.pad_y();
            let line_h = metrics.line_h();
            let visible = super::layout::row_window(
                (log_top - row_top).max(0.),
                (log_bottom - row_top.max(log_top)).max(0.),
                line_h,
                line.row_count(),
            );
            let (left, _) = metrics.inset(line.kind);
            let ink = if announcement {
                line.color
            } else {
                readable_chat_color(line.color)
            };
            for i in visible {
                let row = line.row(i);
                let y = row_top + i as f32 * line_h;
                let width = |v: &str| c.ui.chat_width(v, metrics.font, line.kind.bold());
                if let Some(r) = shell.chat.highlight(index, i) {
                    let x = width(&row[..r.start]);
                    c.ui.fill_rect(
                        log_x + left + x,
                        y,
                        width(&row[..r.end]) - x,
                        line_h,
                        theme::get().accent(0.46),
                    );
                }
                if picking {
                    let distance = (my - (y + line_h * 0.5)).abs();
                    if distance < closest {
                        closest = distance;
                        nearest = Some((index, i, left));
                    }
                }
                c.ui.chat_text(
                    row,
                    log_x + left,
                    paint::baseline(row_top + i as f32 * line_h, line_h, metrics.font),
                    metrics.font,
                    ink,
                    line.kind,
                );
            }
        }
        bottom = top - metrics.gap();
    }
    c.ui.unclip();

    if shell.chat.selecting || pressed {
        let pointer = nearest.map(|(index, i, left)| {
            let line = &shell.chat[index];
            let byte = super::chat_editor::byte_at_x(line.row(i), c.mouse.0 - log_x - left, |v| {
                c.ui.chat_width(v, metrics.font, line.kind.bold())
            });
            (shell.chat.id(index), line.start(i) + byte)
        });
        shell.chat.pointer = pointer;
        shell.chat.move_selection(pointer);
        if !down {
            shell.chat.selecting = false;
        }
    }
    if let Some((at, thumb)) = shell.chat.thumb() {
        let x = log_x + metrics.width;
        if c.hovered(log_x, log_top, log_w, log_h) {
            c.ui.fill_rect(x, log_top, BAR, log_h, Color::new(0., 0., 0., 0.2));
            c.ui.fill_rect(x, log_top + at, BAR, thumb, Color::new(1., 1., 1., 0.2));
        }
        c.hit(x, log_top, BAR, log_h, Action::ChatScrollBar(log_top));
    }

    if !replayer {
        let input_x = x + 10.0;
        let input_y = y + chat_h - panel_pad - input_h;
        let input_w = chat_w - 20.0;

        c.ui.fill_round(
            input_x,
            input_y,
            input_w,
            input_h,
            paint::radius::CONTROL,
            theme::get().INPUT,
        );
        c.ui.stroke_round(
            input_x,
            input_y,
            input_w,
            input_h,
            paint::radius::CONTROL,
            if shell.focus == Focus::Chat { 2.0 } else { 1.0 },
            if shell.focus == Focus::Chat {
                theme::get().ACCENT
            } else {
                theme::get().accent(0.32)
            },
        );
        let inner = input_w - 2. * paint::space::MD;
        let caret_w = c.ui.width(
            shell.chat_editor.before_caret(),
            paint::type_scale::BODY,
            false,
        );
        let text_x = input_x + paint::space::MD - (caret_w - inner + 2.).max(0.);
        if shell.chat_editor.dragging {
            if shell.focus == Focus::Chat {
                let byte = shell.chat_editor.hit(c.mouse.0 - text_x, |s| {
                    c.ui.width(s, paint::type_scale::BODY, false)
                });
                shell.chat_editor.drag_to(byte, down);
            } else {
                shell.chat_editor.dragging = false;
            }
        }
        c.ui.clip(Rect::new(
            input_x + paint::space::MD,
            input_y,
            inner.max(1.),
            input_h,
        ));
        if let Some(r) = shell
            .chat_editor
            .selection()
            .filter(|_| shell.focus == Focus::Chat)
        {
            let left = c.ui.width(
                &shell.chat_input()[..r.start],
                paint::type_scale::BODY,
                false,
            );
            let right =
                c.ui.width(&shell.chat_input()[..r.end], paint::type_scale::BODY, false);
            c.ui.fill_rect(
                text_x + left,
                input_y + 4.,
                right - left,
                input_h - 8.,
                theme::get().accent(0.42),
            );
        }
        let baseline = paint::baseline(input_y, input_h, paint::type_scale::BODY);
        c.ui.text(
            if shell.chat_input().is_empty() && shell.focus != Focus::Chat {
                "Press Enter to chat"
            } else {
                shell.chat_input()
            },
            text_x,
            baseline,
            paint::type_scale::BODY,
            if shell.chat_input().is_empty() {
                theme::get().TEXT_DIM
            } else {
                theme::get().TEXT
            },
            false,
        );
        if shell.focus == Focus::Chat {
            c.ui.caret(
                text_x + caret_w + 1.,
                input_y + 5.0,
                input_h - 10.0,
                theme::get().TEXT,
            );
        }
        c.ui.unclip();
        c.hit(
            input_x,
            input_y,
            input_w,
            input_h,
            if pressed && c.hovered(input_x, input_y, input_w, input_h) {
                Action::ChatCaret(shell.chat_editor.hit(c.mouse.0 - text_x, |s| {
                    c.ui.width(s, paint::type_scale::BODY, false)
                }))
            } else {
                Action::Focus(Focus::Chat)
            },
        );
        if shell.focus == Focus::Chat && !shell.chat_editor.rows.is_empty() {
            let e = &shell.chat_editor;
            let visible = e.rows.iter().skip(e.scroll).take(super::chat_editor::PAGE);
            let w = e.menu_width(|s| c.ui.width(s, 14., false));
            let w = w.min(input_w).max(1.);
            let h = 25. * visible.len() as f32;
            let top = (input_y - h - 2.).max(0.);
            let p = theme::get();
            c.ui.fill_rect(input_x, top, w, h, p.PANEL_A);
            c.ui.clip(Rect::new(input_x, top, w, h));
            for (i, row) in visible.enumerate() {
                let index = e.scroll + i;
                let y = top + i as f32 * 25.;
                let over = c.hovered(input_x, y, w, 25.);
                if index == e.selected || over {
                    c.ui.fill_rect(
                        input_x,
                        y,
                        w,
                        25.,
                        p.accent(if index == e.selected { 0.25 } else { 0.12 }),
                    );
                }
                c.ui.text(
                    &row.label,
                    input_x + 5.,
                    paint::baseline(y, 25., 14.),
                    14.,
                    p.TEXT,
                    false,
                );
                c.hit(input_x, y, w, 25., Action::CompleteChat(index));
            }
            c.ui.unclip();
            c.ui.stroke_round(input_x, top, w, h, 0., 1., p.accent(0.35));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PingSampleKind {
    Reply,
    HighLatency,
    Lost,
}

const HIGH_PING_MS: u32 = 200;
const PING_GRAPH_MAX_MS: u32 = 600;

struct InlineText<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> InlineText<N> {
    fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    fn push_str(&mut self, text: &str) {
        std::fmt::Write::write_str(self, text).expect("HUD label fits its inline buffer");
    }

    fn push_fmt(&mut self, args: std::fmt::Arguments<'_>) {
        std::fmt::write(self, args).expect("HUD label fits its inline buffer");
    }

    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("HUD labels are valid UTF-8")
    }
}

impl<const N: usize> std::fmt::Write for InlineText<N> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let Some(end) = self.len.checked_add(text.len()) else {
            return Err(std::fmt::Error);
        };
        if end > N {
            return Err(std::fmt::Error);
        }
        self.bytes[self.len..end].copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

fn ping_sample_kind(sample: Option<u32>) -> PingSampleKind {
    match sample {
        None => PingSampleKind::Lost,
        Some(ms) if ms >= HIGH_PING_MS => PingSampleKind::HighLatency,
        Some(_) => PingSampleKind::Reply,
    }
}

fn draw_stats(c: &mut Canvas, shell: &Shell) {
    let p = theme::get();

    let screen_w = c.width().max(1.);
    let w = screen_w.min(168.);
    let x = if screen_w - w >= 16. { 8. } else { 0. };
    let (y, h) = (8., 44.);
    c.ui.fill_round(x, y, w, h, 8., p.strong(0.78));
    c.ui.stroke_round(x, y, w, h, 8., 1., p.with_alpha(p.TEXT_HEAD, 0.12));

    let sample = (shell.fps > 0.).then_some(shell.fps);
    let mut fps_text = InlineText::<64>::new();
    if let Some(f) = sample {
        fps_text.push_fmt(format_args!("{f:.0}"));
    } else {
        fps_text.push_str("—");
    }
    let left = x + 8.;
    let fps_width = c
        .ui
        .text(fps_text.as_str(), left, y + 17., 15., p.TEXT_HEAD, true);
    c.ui.text("FPS", left + fps_width + 3., y + 16., 8., p.TEXT_DIM, true);

    let mut ping_text = InlineText::<48>::new();
    match shell.ping_stats() {
        (Some(a), Some(b)) => ping_text.push_fmt(format_args!("Ping {a}–{b} ms")),
        _ => ping_text.push_str("Ping —"),
    }
    let right = x + w - 8.;
    let ping_room = (right - (left + fps_width + 24.)).max(0.);
    let ping = c
        .ui
        .truncate_ref(ping_text.as_str(), ping_room, 8., true);
    let ping_width = c.ui.width_semibold(&ping, 8.);
    c.ui.text_semibold(&ping, right - ping_width, y + 16., 8., p.TEXT_DIM);

    const BARS: usize = 24;
    let graph_y = y + 20.;
    let graph_h = 8.;
    let graph_w = (w - 16.).max(1.);
    let step = graph_w / BARS as f32;
    c.ui.fill_rect(left, graph_y + graph_h - 1., graph_w, 1., p.accent(0.16));
    let samples = &shell.live.ping_history;
    let visible = samples.len().min(BARS);
    let first_slot = BARS - visible;
    for (i, sample) in samples.iter().skip(samples.len() - visible).enumerate() {
        let kind = ping_sample_kind(*sample);
        let (value, color, lost) = match (kind, *sample) {
            (PingSampleKind::Reply, Some(ms)) => (ms as f32, p.GREEN_B, false),
            (PingSampleKind::HighLatency, Some(ms)) => (ms as f32, p.RED_A, false),
            (PingSampleKind::Lost, None) => (PING_GRAPH_MAX_MS as f32, p.RED_A, true),
            _ => unreachable!("ping sample kind matches its value"),
        };
        let bar_h = if lost {
            graph_h
        } else {
            ((value.min(PING_GRAPH_MAX_MS as f32) / PING_GRAPH_MAX_MS as f32) * graph_h)
                .max(if value > 0. { 2. } else { 0. })
        };
        let bar_w = (step * 0.58).max(1.5);
        let bar_x = left + (first_slot + i) as f32 * step + (step - bar_w) * 0.5;
        let bar_y = graph_y + graph_h - bar_h;
        c.ui.fill_round(bar_x, bar_y, bar_w, bar_h, bar_w * 0.35, color);
        if lost {

            c.ui.line(
                bar_x + 0.5,
                graph_y + 2.,
                bar_x + bar_w - 0.5,
                graph_y + graph_h - 2.,
                1.,
                p.TEXT_HEAD,
            );
        }
    }

    let mut input_text = InlineText::<128>::new();
    match shell.input_lag_ms {
        Some(ms) => input_text.push_fmt(format_args!("Local input → frame: {ms:.1} ms")),
        None => input_text.push_str("Local input → frame: —"),
    }
    let input = c
        .ui
        .truncate_ref(input_text.as_str(), (w - 16.).max(1.), 8., false);
    c.ui.text(&input, left, y + 39., 8., p.TEXT_DIM, false);
}

fn draw_replay_controls(c: &mut Canvas, playback: &ReplayPlayback) {
    let width = c.width();
    let height = c.height();
    let vw = width / 100.0;
    let card_w = (vw * 48.0).min(600.0);
    let chat_w = (vw * 38.0).min(460.0);
    let group = card_w + 22.0 + chat_w;
    let x = width / 2.0 - group / 2.0;

    let head_h = 44.0;
    let bar_h = 41.0;
    let body_h = 61.0;
    let card_h = head_h + bar_h + body_h;
    let y = height - 14.0 - card_h;

    surface(
        c,
        x,
        y,
        card_w,
        card_h,
        16.0,
        theme::get().PANEL_A,
        theme::get().PANEL_B,
    );

    c.ui.fill_round4(
        x + 1.0,
        y + 1.0,
        card_w - 2.0,
        head_h - 3.0,
        [15.0, 15.0, 0.0, 0.0],
        Color::new(1.0, 1.0, 1.0, 0.035),
    );
    c.ui.fill_rect(
        x + 1.0,
        y + head_h - 2.0,
        card_w - 2.0,
        2.0,
        theme::get().BTN_A,
    );

    let head_base = paint::baseline(y + 12.0, 21.0, 14.0);
    c.ui.icon(icon::PLAY, x + 16.0, head_base, 13.0, theme::get().BTN_A);
    c.ui.text_semibold(
        "Repetición",
        x + 16.0 + 13.0 + 9.0,
        head_base,
        14.0,
        theme::get().TEXT_HEAD,
    );

    let time_label = format!(
        "{} / {}",
        format_time(playback.frame),
        format_time(playback.replay.total_frames)
    );
    let time_text_w = c.ui.width_semibold(&time_label, 13.0);
    let pill_w = time_text_w + 26.0;
    let pill_h = 21.0;
    let pill_x = x + card_w - 16.0 - pill_w;
    let pill_y = y + 12.0;
    c.ui.fill_round(
        pill_x,
        pill_y,
        pill_w,
        pill_h,
        999.0,
        Color::new(0.0, 0.0, 0.0, 0.28),
    );
    c.ui.stroke_round(
        pill_x,
        pill_y,
        pill_w,
        pill_h,
        999.0,
        1.0,
        Color::new(1.0, 1.0, 1.0, 0.12),
    );
    c.ui.text_semibold(
        &time_label,
        pill_x + (pill_w - time_text_w) / 2.0,
        paint::baseline(pill_y, pill_h, 13.0),
        13.0,
        theme::get().TEXT,
    );

    let track_x = x + 18.0;
    let track_w = card_w - 36.0;
    let track_y = y + head_h + 15.0;
    let track_h = 24.0;
    let bg_h = 8.0;
    let bg_y = track_y + (track_h - bg_h) / 2.0;
    c.ui.fill_round(
        track_x,
        bg_y,
        track_w,
        bg_h,
        999.0,
        Color::new(1.0, 1.0, 1.0, 0.16),
    );
    let total = playback.replay.total_frames.max(1);
    let progress = (playback.frame as f32 / total as f32).clamp(0.0, 1.0);
    if progress > 0.0 {

        c.ui.fill_hgrad(
            track_x,
            bg_y,
            (track_w * progress).max(1.0),
            bg_h,
            theme::get().BTN_A,
            theme::get().BTN_HOVER_A,
        );
    }
    for marker in &playback.replay.goal_markers {
        let mx = track_x + track_w * (marker.frame_no as f32 / total as f32).clamp(0.0, 1.0);

        let color = if marker.team_id == 2 {
            theme::get().TEAM_RED_TEXT
        } else {
            theme::get().TEAM_BLUE_TEXT
        };
        c.ui.fill_round(
            mx - 1.5,
            track_y + (track_h - 15.0) / 2.0,
            3.0,
            15.0,
            2.0,
            color,
        );
    }
    if c.hovered(track_x, track_y, track_w, track_h) {
        let fraction = ((c.mouse.0 - track_x) / track_w).clamp(0.0, 1.0);
        let seconds = fraction * total as f32 / 60.0;

        let tip = format_time((seconds * 60.0) as u32);
        let tip_w = c.ui.width(&tip, 12.0, false) + 16.0;
        let tip_h = 20.0;
        let tip_x = (c.mouse.0 - tip_w / 2.0).clamp(x + 2.0, x + card_w - 2.0 - tip_w);
        let tip_y = track_y - 8.0 - tip_h;
        surface(
            c,
            tip_x,
            tip_y,
            tip_w,
            tip_h,
            paint::radius::SM,
            theme::get().PANEL_A,
            theme::get().PANEL_DARK,
        );
        c.ui.text(
            &tip,
            tip_x + 8.0,
            paint::baseline(tip_y, tip_h, 12.0),
            12.0,
            theme::get().TEXT_HEAD,
            false,
        );
        c.hit(
            track_x,
            track_y,
            track_w,
            track_h,
            Action::ReplayTarget((fraction as f64 * f64::from(total)) as u32),
        );
    }

    let body_top = y + head_h + bar_h + 11.0;
    let btn_h = 36.0;
    let gap = 8.0;
    let icon_btn_w = 13.0 + 28.0;
    let mut bx = x + 16.0;

    let transport = [
        (icon::TO_START, Action::ReplayRestart),
        (
            if playback.paused {
                icon::PLAY
            } else {
                icon::PAUSE
            },
            Action::ReplayToggle,
        ),
    ];
    for (glyph, action) in transport {
        let hover = c.hovered(bx, body_top, icon_btn_w, btn_h);
        let (fg, dy) = paint_button(c, bx, body_top, icon_btn_w, btn_h, ButtonStyle::Blue, hover);
        c.ui.icon(
            glyph,
            bx + (icon_btn_w - 13.0) / 2.0,
            paint::baseline(body_top + dy, btn_h, 13.0),
            13.0,
            fg,
        );
        c.hit(bx, body_top, icon_btn_w, btn_h, action);
        bx += icon_btn_w + gap;
    }

    for (label, action) in [
        ("-", Action::ReplaySpeed(-1)),
        ("+", Action::ReplaySpeed(1)),
    ] {
        let w = (c.ui.width_semibold(label, 13.0) + 28.0).max(38.0);
        let hover = c.hovered(bx, body_top, w, btn_h);
        let (fg, dy) = paint_button(c, bx, body_top, w, btn_h, ButtonStyle::Blue, hover);
        c.ui.text_semibold(
            label,
            bx + (w - c.ui.width_semibold(label, 13.0)) / 2.0,
            paint::baseline(body_top + dy, btn_h, 13.0),
            13.0,
            fg,
        );
        c.hit(bx, body_top, w, btn_h, action);
        bx += w + gap;
        if label == "-" {
            let speed = format!("{}x", speed_text(playback.speed));
            let speed_w = 40.0;
            c.ui.text_semibold(
                &speed,
                bx + (speed_w - c.ui.width_semibold(&speed, 14.0)) / 2.0,
                paint::baseline(body_top, btn_h, 14.0),
                14.0,
                theme::get().TEXT_MID,
            );
            bx += speed_w + gap;
        }
    }

    let leave_label = "Leave";
    let leave_w = (c.ui.width_semibold(leave_label, 13.0) + 28.0).max(38.0);
    let export_label = "Exportar";
    let caret_w = 10.0;
    let export_w = (c.ui.width_semibold(export_label, 13.0) + 28.0 + 6.0 + caret_w).max(38.0);
    let leave_x = x + card_w - 16.0 - leave_w;
    let export_x = leave_x - gap - export_w;

    let export_hover = c.hovered(export_x, body_top, export_w, btn_h);
    let export_y = body_top + if export_hover { 1.0 } else { 0.0 };
    c.ui.fill_vgrad_round(
        export_x,
        export_y,
        export_w,
        btn_h,
        10.0,
        theme::get().accent(if export_hover { 0.42 } else { 0.32 }),
        theme::get().accent(if export_hover { 0.22 } else { 0.14 }),
    );
    c.ui.stroke_round(
        export_x,
        export_y,
        export_w,
        btn_h,
        10.0,
        1.0,
        theme::get().accent(0.5),
    );
    let export_base = paint::baseline(export_y, btn_h, 13.0);
    c.ui.text_semibold(
        export_label,
        export_x + 14.0,
        export_base,
        13.0,
        theme::get().TEXT_HEAD,
    );
    let caret_x = export_x + 14.0 + c.ui.width_semibold(export_label, 13.0) + 6.0;
    let caret_cy = export_y + btn_h / 2.0;
    c.ui.fill_triangle(
        (caret_x, caret_cy - 3.0),
        (caret_x + caret_w, caret_cy - 3.0),
        (caret_x + caret_w / 2.0, caret_cy + 3.0),
        theme::get().TEXT_HEAD,
    );
    c.hit(export_x, export_y, export_w, btn_h, Action::ReplayExport);

    let leave_hover = c.hovered(leave_x, body_top, leave_w, btn_h);
    let leave_y = body_top + if leave_hover { 1.0 } else { 0.0 };
    c.ui.fill_vgrad_round(
        leave_x,
        leave_y,
        leave_w,
        btn_h,
        10.0,
        if leave_hover {
            theme::get().BTN_HOVER_A
        } else {
            theme::get().BTN_A
        },
        if leave_hover {
            theme::get().BTN_HOVER_B
        } else {
            theme::get().BTN_B
        },
    );
    c.ui.stroke_round(
        leave_x,
        leave_y,
        leave_w,
        btn_h,
        10.0,
        1.0,
        theme::get().accent(if leave_hover { 0.55 } else { 0.35 }),
    );
    c.ui.text_semibold(
        leave_label,
        leave_x + (leave_w - c.ui.width_semibold(leave_label, 13.0)) / 2.0,
        paint::baseline(leave_y, btn_h, 13.0),
        13.0,
        theme::get().TEXT_HEAD,
    );
    c.hit(leave_x, leave_y, leave_w, btn_h, Action::ReplayLeave);
}

fn speed_text(speed: f64) -> String {
    if (speed - speed.round()).abs() < 0.01 {
        format!("{:.0}", speed)
    } else {
        format!("{speed}")
    }
}

fn format_time(frames: u32) -> String {
    let seconds = frames / 60;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub(super) use super::room_panel::draw as room_view;

pub fn dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();

    let scrim = theme::get().strong(0.80);
    let strength = if shell.dialog == Dialog::Settings {
        0.72
    } else {
        1.0
    };
    let open = shell.dialog_alpha();
    let alpha = scrim.a * open * strength;
    c.ui.fill_rect(
        0.0,
        0.0,
        width,
        height,
        Color::new(scrim.r, scrim.g, scrim.b, alpha),
    );
    c.hit_blocker(0.0, 0.0, width, height);
    match shell.dialog {
        Dialog::Settings => settings_view::settings_dialog(shell, c),
        Dialog::PickStadium => pick_stadium_dialog(shell, c),
        Dialog::ChangeLocation => change_location_dialog(shell, c),
        Dialog::KickPlayer => kick_dialog(shell, c),
        Dialog::PlayerMenu => player_menu_dialog(shell, c),
        Dialog::RoomLink => room_link_dialog(shell, c),
        Dialog::Simple => simple_dialog(shell, c),
        Dialog::JoinInfo => join_dialog(shell, c),
        Dialog::None => {}
    }
}

fn pick_stadium_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let w = 400.0_f32.min(width - 20.0);
    let h = 400.0_f32.min(height - 20.0);
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Pick a stadium");

    let list_x = x + 10.0;
    let list_y = y + 10.0 + TITLE_BLOCK;
    let list_w = w - 20.0 - 100.0 - 6.0;
    let list_h = h - (list_y - y) - 10.0;
    c.ui.clip(Rect::new(list_x, list_y, list_w, list_h));
    let row_h = 22.0;
    for index in
        super::layout::row_window(shell.stadium_scroll, list_h, row_h, shell.stadiums.len())
    {
        let choice = &shell.stadiums[index];
        let ry = list_y + index as f32 * row_h - shell.stadium_scroll;
        let selected = shell.stadium_selected == Some(index);
        let hover = c.hovered(list_x, ry, list_w, row_h);
        if selected {
            c.ui.fill_rect(list_x, ry, list_w, row_h, theme::get().PANEL_HOVER);
        } else if hover {
            c.ui.fill_rect(list_x, ry, list_w, row_h, theme::get().PANEL_LIGHT);
        }
        let color = if !choice.bundled() {
            theme::get().GOLD
        } else {
            theme::get().TEXT
        };
        c.ui.text(
            &choice.name,
            list_x + 6.0,
            paint::baseline(ry, row_h, 14.0),
            14.0,
            color,
            false,
        );
        let first = ry.max(list_y);
        let end = (ry + row_h).min(list_y + list_h);
        c.hit(
            list_x,
            first,
            list_w,
            end - first,
            Action::SelectStadium(index),
        );
    }
    c.ui.unclip();

    let bx = x + w - 10.0 - 100.0;
    let mut by = list_y;
    let enabled = shell.stadium_selected.is_some();
    button(
        c,
        bx,
        by,
        100.0,
        25.0,
        "Pick",
        if enabled {
            ButtonStyle::Blue
        } else {
            ButtonStyle::Disabled
        },
        Action::ConfirmStadium,
    );
    by += 31.0;
    let custom = shell
        .stadium_selected
        .and_then(|index| shell.stadiums.get(index))
        .is_some_and(|s| !s.bundled());
    button(
        c,
        bx,
        by,
        100.0,
        25.0,
        "Delete",
        if custom {
            ButtonStyle::Blue
        } else {
            ButtonStyle::Disabled
        },
        Action::DeleteStadium,
    );
    by += 31.0;
    button(
        c,
        bx,
        by,
        100.0,
        25.0,
        "Load",
        ButtonStyle::Blue,
        Action::LoadStadium,
    );
    by += 31.0;
    button(
        c,
        bx,
        by,
        100.0,
        25.0,
        "Export",
        ButtonStyle::Blue,
        Action::ExportStadium,
    );
    button(
        c,
        bx,
        y + h - 35.0,
        100.0,
        25.0,
        "Cancel",
        ButtonStyle::Blue,
        Action::CloseDialog,
    );
}

fn change_location_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let w = 400.0_f32.min(width - 20.0);
    let h = 500.0_f32.min(height - 20.0);
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Change Location");

    let list_x = x + 10.0;
    let list_y = y + 10.0 + TITLE_BLOCK;
    let list_w = w - 20.0 - 100.0 - 6.0;
    let list_h = h - (list_y - y) - 10.0;
    c.ui.clip(Rect::new(list_x, list_y, list_w, list_h));
    let row_h = 22.0;
    let mut ry = list_y - shell.location_scroll;
    for (index, (name, code, _, _)) in countries::COUNTRIES.iter().enumerate() {
        if ry + row_h >= list_y && ry <= list_y + list_h {
            let selected = shell.location_selected == Some(index);
            let hover = c.hovered(list_x, ry, list_w, row_h);
            if selected {
                c.ui.fill_rect(list_x, ry, list_w, row_h, theme::get().PANEL_HOVER);
            } else if hover {
                c.ui.fill_rect(list_x, ry, list_w, row_h, theme::get().PANEL_LIGHT);
            }
            c.ui.flag(code, list_x + 6.0, ry + 5.5);
            c.ui.text(
                name,
                list_x + 28.0,
                paint::baseline(ry, row_h, 14.0),
                14.0,
                theme::get().TEXT,
                false,
            );
            c.hit(list_x, ry, list_w, row_h, Action::SelectLocation(index));
        }
        ry += row_h;
    }
    c.ui.unclip();

    let bx = x + w - 10.0 - 100.0;
    button(
        c,
        bx,
        list_y,
        100.0,
        25.0,
        "Change",
        ButtonStyle::Blue,
        Action::ConfirmLocation,
    );
    button(
        c,
        bx,
        list_y + 25.0 + 6.0,
        100.0,
        25.0,
        "Cancel",
        ButtonStyle::Blue,
        Action::CloseDialog,
    );
}

fn kick_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let w = 300.0_f32.max(
        c.ui.width_semibold(
            &format!("Kick {}", shell.player_name(shell.kick.player)),
            20.0,
        ) + 40.0,
    );
    let w = w.min(width - 20.0);

    let h = 161.0_f32.min(height - 20.0);
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(
        c,
        x,
        y,
        w,
        &format!("Kick {}", shell.player_name(shell.kick.player)),
    );

    let ix = x + 10.0;
    let iw = w - 20.0;
    let mut iy = y + 10.0 + TITLE_BLOCK;
    label_input(
        c,
        ix,
        iy,
        iw,
        "Reason: ",
        &shell.kick.reason,
        Focus::KickReason,
    );
    iy += 31.0;
    let ban_label = format!(
        "Ban from rejoining: {}",
        if shell.kick.ban { "Yes" } else { "No" }
    );
    let hover = c.hovered(ix, iy, iw, 25.0);
    let (bg, fg) = button_colors(ButtonStyle::Blue, hover);
    c.ui.fill_round(ix, iy, iw, 25.0, 5.0, bg);
    let baseline = button_baseline(iy, 15.0);
    c.ui.icon(icon::BLOCK, ix + 15.0, baseline, 15.0, fg);
    c.ui.text(&ban_label, ix + 15.0 + 15.0 + 3.0, baseline, 15.0, fg, true);
    c.hit(ix, iy, iw, 25.0, Action::ToggleKickBan);
    iy += 31.0;

    let half = (iw - 6.0) / 2.0;
    button(
        c,
        ix,
        iy,
        half,
        25.0,
        "Cancel",
        ButtonStyle::Blue,
        Action::CloseDialog,
    );
    button(
        c,
        ix + half + 6.0,
        iy,
        half,
        25.0,
        "Kick",
        ButtonStyle::Blue,
        Action::ConfirmKick,
    );
}

fn player_menu_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let id = shell.room_player.unwrap_or(0);
    let player = shell
        .game
        .as_ref()
        .and_then(|game| game.players.iter().find(|player| player.id == id));
    let name = player
        .map(|player| player.name.clone())
        .unwrap_or_else(|| "Player".into());
    let admin = player.map(|player| player.is_admin).unwrap_or(false);
    let w = 200.0_f32.max(c.ui.width_semibold(&name, 20.0) + 40.0);
    let h = 161.0;
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, &name);

    let ix = x + 10.0;
    let iw = w - 20.0;
    let mut iy = y + 10.0 + TITLE_BLOCK;
    button(
        c,
        ix,
        iy,
        iw,
        25.0,
        if admin { "Remove Admin" } else { "Give Admin" },
        ButtonStyle::Blue,
        Action::RoomAdmin(id),
    );
    iy += 31.0;
    button(
        c,
        ix,
        iy,
        iw,
        25.0,
        "Kick",
        ButtonStyle::Blue,
        Action::RoomKick(id),
    );
    iy += 31.0;
    button(
        c,
        ix,
        iy,
        iw,
        25.0,
        "Close",
        ButtonStyle::Blue,
        Action::CloseDialog,
    );
}

fn room_link_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let w = 400.0_f32.min(width - 20.0);

    let h = 160.0_f32.min(height - 20.0);
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Room link");

    let ix = x + 10.0;
    let iw = w - 20.0;
    let mut ty = y + 10.0 + TITLE_BLOCK;
    c.ui.text(
        "Use this url to link others directly into this room.",
        ix,
        paint::baseline(ty, 19.6, 14.0),
        14.0,
        theme::get().TEXT,
        false,
    );
    ty += 19.6 + 6.0;
    c.ui.fill_round(ix, ty, iw, 19.0, 5.0, theme::get().PANEL_DARK);
    c.ui.text(
        &c.ui.truncate(&shell.room_link, iw - 20.0, 14.0, false),
        ix + 10.0,
        paint::baseline(ty, 19.0, 14.0),
        14.0,
        theme::get().TEXT,
        false,
    );
    c.hit(ix, ty, iw, 19.0, Action::CopyRoomLink);

    let by = ty + 19.0 + 6.0 + 10.0;
    let half = (iw - 6.0) / 2.0;
    button(
        c,
        ix,
        by,
        half,
        25.0,
        "Cerrar",
        ButtonStyle::Blue,
        Action::CloseDialog,
    );
    button(
        c,
        ix + half + 6.0,
        by,
        half,
        25.0,
        "Copiar al portapapeles",
        ButtonStyle::Blue,
        Action::CopyRoomLink,
    );
}

fn simple_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let w = 300.0_f32.max(c.ui.width_semibold(&shell.simple.title, 20.0) + 40.0);
    let iw = w - 20.0;
    let lines = wrap(&shell.simple.content, iw, 14.0);

    let h = 10.0 + 34.0 + 20.0 + lines.len() as f32 * 19.6 + 6.0 + 10.0 + 25.0 + 10.0;
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, &shell.simple.title);

    let ix = x + 10.0;
    let mut ty = y + 10.0 + TITLE_BLOCK;
    for line in &lines {
        c.ui.text(
            line,
            ix,
            paint::baseline(ty, 19.6, 14.0),
            14.0,
            theme::get().TEXT,
            false,
        );
        ty += 19.6;
    }

    let count = shell.simple.buttons.len().max(1) as f32;
    let gap = 6.0;
    let bw = (iw - gap * (count - 1.0)) / count;
    let by = ty + 6.0 + 10.0;
    let mut bx = ix;
    if shell.simple.buttons.is_empty() {
        button(
            c,
            bx,
            by,
            bw,
            25.0,
            "Ok",
            ButtonStyle::Blue,
            Action::CloseDialog,
        );
    } else {
        for (index, label) in shell.simple.buttons.iter().enumerate() {
            let action = simple_dialog_button_action(&shell.simple, index, label);
            button(c, bx, by, bw, 25.0, label, ButtonStyle::Blue, action);
            bx += bw + gap;
        }
    }
}

fn simple_dialog_button_action(
    simple: &super::SimpleDialogState,
    index: usize,
    label: &str,
) -> Action {
    if index == 0 {
        simple.primary.clone().unwrap_or(Action::CloseDialog)
    } else {
        simple
            .affirmative
            .clone()
            .unwrap_or_else(|| Action::Toast(label.to_owned()))
    }
}

fn join_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let w = 460.0_f32.min(width - 20.0);
    let show_input = !shell.captcha_active;
    let h = if show_input { 220.0 } else { 170.0 };
    let x = (width - w) / 2.0;
    let y = (height - h) / 2.0 + shell.dialog_slide();
    panel(c, x, y, w, h);
    title_in_dialog(c, x, y, w, "Verificación");

    let ix = x + 10.0;
    let mut ty = y + 10.0 + TITLE_BLOCK;
    let status = if shell.captcha_active {
        "Completá la verificación en la ventana que se abrió."
    } else if shell.pending_host.is_some() {
        "Pegá el token headless (thr1...) para crear la sala."
    } else if let Some(error) = shell.captcha_error.as_deref() {
        error
    } else {
        "Pegá el token de verificación para continuar."
    };
    for line in wrap(status, w - 20.0, 14.0).into_iter().take(3) {
        c.ui.text(line.as_str(), ix, paint::baseline(ty, 19.6, 14.0), 14.0, theme::get().TEXT, false);
        ty += 19.6;
    }

    if show_input {
        if let Some(error) = shell.captcha_error.as_deref() {
            if !shell.pending_host.is_some() {
                for line in wrap(error, w - 20.0, 12.0).into_iter().take(2) {
                    c.ui.text(line.as_str(), ix, paint::baseline(ty, 16.0, 12.0), 12.0, theme::get().TEAM_RED_TEXT, false);
                    ty += 16.0;
                }
            }
        }
        label_input_w(
            c,
            ix,
            y + h - 78.0,
            w - 20.0,
            Some(44.0),
            "Token",
            &shell.token,
            Focus::Token,
        );
    }

    let by = y + h - 35.0;
    let half = ((w - 26.0) / 2.0).max(80.0);
    button(c, ix, by, half, 25.0, "Cancelar", ButtonStyle::Blue, Action::CloseDialog);
    if show_input {
        button(c, ix + half + 6.0, by, half, 25.0, "Continuar", ButtonStyle::Green, Action::ConfirmJoin);
    } else {
        button(c, ix + half + 6.0, by, half, 25.0, "Reintentar", ButtonStyle::Green, Action::RetryCaptcha);
    }
}

fn wrap(text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };

        let estimated = candidate.chars().count() as f32 * size * 0.5;
        if estimated > width && !current.is_empty() {
            lines.push(current);
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

pub(super) fn wrap_ui(c: &Canvas, text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if c.ui.width(&candidate, size, false) > width && !current.is_empty() {
                lines.push(current);
                current = word.to_string();
            } else {
                current = candidate;
            }
        }
        lines.push(current);
    }
    lines
}

pub(super) fn strip_html(html: &str) -> String {
    let mut text = html
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<br>", "\n")
        .replace("</p>", "\n");
    let mut out = String::new();
    let mut in_tag = false;
    for ch in text.drain(..) {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

pub(super) fn draw_notice(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, lines: &[String]) {
    surface(
        c,
        x,
        y,
        w,
        h,
        paint::radius::MD,
        theme::get().PANEL_A,
        theme::get().PANEL_B,
    );
    let mut ty = y + 10.0;
    for line in lines {
        c.ui.text(
            line,
            x + 10.0,
            paint::baseline(ty, 21.0, 14.0),
            14.0,
            theme::get().TEXT,
            false,
        );
        ty += 21.0;
    }

    let icon_x = x + w - 7.0 - 15.0;
    let icon_y = y + 9.0;
    c.ui.icon(
        icon::CANCEL,
        icon_x,
        paint::baseline(icon_y, 15.0, 15.0),
        15.0,
        theme::get().TEXT,
    );
    c.hit(icon_x, icon_y, 15.0, 15.0, Action::CloseNotice);
}
