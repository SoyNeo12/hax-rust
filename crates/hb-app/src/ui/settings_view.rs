use macroquad::prelude::*;

use crate::content::field_presets::FIELD_PRESETS;

use super::paint::{self, Ui};
use super::screens::{self, Canvas};
use super::theme_editor::{self, ThemeEditorAction};
use super::{
    anim, countries, theme, Action, AuthEditorState, Dialog, Focus, Shell, INPUT_ACTIONS,
};

fn cover_source(texture: &Texture2D, box_w: f32, box_h: f32) -> Rect {
    cover_source_size(texture.width(), texture.height(), box_w, box_h)
}

fn cover_source_size(tex_w: f32, tex_h: f32, box_w: f32, box_h: f32) -> Rect {
    let scale = (box_w / tex_w).max(box_h / tex_h);
    let view_w = box_w / scale;
    let view_h = box_h / scale;
    Rect::new(
        (tex_w - view_w) / 2.0,
        (tex_h - view_h) / 2.0,
        view_w,
        view_h,
    )
}

const SETTINGS_TABS: [&str; 9] = [
    "Vídeo",
    "Sonido",
    "Controles",
    "Visuales",
    "Temas",
    "Perfil",
    "Auth",
    "Optimización",
    "Otros",
];

pub(super) const SETTINGS_TAB_VIDEO: usize = 0;
const SETTINGS_TAB_SOUND: usize = 1;
const SETTINGS_TAB_INPUT: usize = 2;
const SETTINGS_TAB_VISUALS: usize = 3;
pub(super) const SETTINGS_TAB_THEMES: usize = 4;
pub(super) const SETTINGS_TAB_PROFILE: usize = 5;
pub(super) const SETTINGS_TAB_AUTH: usize = 6;
const SETTINGS_TAB_OPTIM: usize = 7;
const SETTINGS_TAB_MISC: usize = 8;

const SETTINGS_VIEWMODES: [&str; 9] = [
    "Dynamic",
    "Restricted 840x410",
    "Fixed zoom · 1×",
    "Fixed zoom · 1.25×",
    "Fixed zoom · 1.5×",
    "Fixed zoom · 1.75×",
    "Fixed zoom · 2×",
    "Fixed zoom · 2.25×",
    "Fixed zoom · 2.5×",
];
const SETTINGS_RES: [&str; 4] = ["100%", "75%", "50%", "25%"];
const SETTINGS_DENSITIES: [&str; 3] = ["Compacta", "Normal", "Cómoda"];
const SETTINGS_GAME_RES: [&str; 10] = [
    "Nativa",
    "16:9 (1024 × 576)",
    "4:3 (1024 × 768)",
    "16:9 (1280 × 720)",
    "5:4 (1280 × 1024)",
    "16:10 (1440 × 900)",
    "16:9 (1600 × 900)",
    "16:9 (1920 × 1080)",
    "21:9 (2560 × 1080)",
    "3:1 / 12:4 (2880 × 960)",
];
const SETTINGS_FONTS: [&str; 21] = [
    "Predeterminada (Open Sans)",
    "Segoe UI",
    "Arial",
    "Verdana",
    "Tahoma",
    "Trebuchet MS",
    "Calibri",
    "Roboto",
    "Georgia",
    "Times New Roman",
    "Palatino",
    "Serif",
    "Cascadia Code",
    "Consolas",
    "Courier New",
    "Lucida Console",
    "Monospace",
    "Impact",
    "Comic Sans MS",
    "Cursiva",
    "Fantasía",
];
const SETTINGS_CHAT: [&str; 4] = ["Normal", "Pequeño", "Grande", "Enorme"];

pub(super) const CHAT_FONT_SIZES: [f32; 4] = [14.0, 11.0, 15.0, 18.0];

pub(super) fn setting_options(setting: super::Setting) -> Vec<String> {
    let values: &[&str] = match setting {
        super::Setting::ViewMode => &SETTINGS_VIEWMODES,
        super::Setting::FpsLimit => {
            return super::FPS_LIMITS
                .iter()
                .map(|&(_, label)| label.to_owned())
                .collect()
        }
        super::Setting::ResScale => &SETTINGS_RES,
        super::Setting::Density => &SETTINGS_DENSITIES,
        super::Setting::GameRes => &SETTINGS_GAME_RES,
        super::Setting::Font => &SETTINGS_FONTS,
        super::Setting::ChatSize => &SETTINGS_CHAT,
        super::Setting::ChatOpacity => {
            return (20..=100)
                .step_by(5)
                .map(|value| value.to_string())
                .collect();
        }
        super::Setting::CameraSmooth => &["Instantáneo", "Suave", "Normal", "Cinemático"],
        _ => &[],
    };
    values.iter().map(|value| (*value).to_string()).collect()
}

fn themed_alpha(alpha: f32) -> Color {
    let mut color = theme::get().TEXT_HEAD;
    color.a = alpha;
    color
}

fn settings_line() -> Color {

    themed_alpha(0.11)
}

fn settings_card_fill() -> Color {

    themed_alpha(0.05)
}

fn settings_card_hover_fill() -> Color {

    themed_alpha(0.09)
}

#[derive(Clone, Copy)]
struct SettingsMetrics {

    pad_y: f32,

    pad_x: f32,

    gap: f32,

    fs: f32,

    title: f32,

    hint: f32,

    tab_pad_y: f32,

    tab_pad_x: f32,

    ctl: f32,
}

impl SettingsMetrics {
    fn new(density: usize) -> Self {
        match density {
            0 => Self {
                pad_y: 7.0,
                pad_x: 11.0,
                gap: 4.0,
                fs: 12.0,
                title: 12.0,
                hint: 10.5,
                tab_pad_y: 6.0,
                tab_pad_x: 10.0,
                ctl: 28.0,
            },
            2 => Self {
                pad_y: 17.0,
                pad_x: 20.0,
                gap: 12.0,
                fs: 14.0,
                title: 14.5,
                hint: 12.5,
                tab_pad_y: 12.0,
                tab_pad_x: 14.0,
                ctl: 38.0,
            },
            _ => Self {
                pad_y: 12.0,
                pad_x: 14.0,
                gap: 8.0,
                fs: 13.0,
                title: 13.0,
                hint: 11.5,
                tab_pad_y: 9.0,
                tab_pad_x: 12.0,
                ctl: 32.0,
            },
        }
    }

    fn control_row_h(&self) -> f32 {
        self.pad_y * 2.0 + self.ctl
    }

    fn hinted_row_h(&self) -> f32 {
        self.pad_y * 2.0 + self.title * 1.45 + 3.0 + self.hint * 1.45
    }

    fn toggle_row_h(&self) -> f32 {
        self.pad_y * 2.0 + 22.0
    }

    fn tab_h(&self) -> f32 {
        self.tab_pad_y * 2.0 + 13.0 * 1.2
    }
}

fn hex_color(hex: &str) -> Color {
    if hex.len() != 7
        || !hex.starts_with('#')
        || !hex.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
    {
        return theme::get().TEXT;
    }
    let channel = |range: std::ops::Range<usize>| -> f32 {
        u8::from_str_radix(&hex[range], 16).unwrap_or(255) as f32 / 255.0
    };
    Color::new(channel(1..3), channel(3..5), channel(5..7), 1.0)
}

fn spaced_text(
    ui: &Ui,
    text: &str,
    x: f32,
    baseline_y: f32,
    size: f32,
    spacing: f32,
    color: Color,
) -> f32 {
    let mut cursor = x;
    for ch in text.chars() {
        let mut buffer = [0u8; 4];
        let glyph = ch.encode_utf8(&mut buffer);
        cursor += ui.text(glyph, cursor, baseline_y, size, color, true) + spacing;
    }
    (cursor - spacing - x).max(0.0)
}

fn settings_card_box(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, hover: bool) {
    let radius = 13.0;
    let p = theme::get();
    let tint = if hover {
        settings_card_hover_fill()
    } else {
        settings_card_fill()
    };
    let border = if hover {
        p.accent(0.48)
    } else {
        settings_line()
    };
    c.ui.glass_card(x, y, w, h, radius, tint, border);
    if hover {
        c.ui.fill_round(x + 1.0, y + 6.0, 2.5, (h - 12.0).max(1.0), 1.25, p.ACCENT_BRIGHT);
    }
}

struct SettingsCursor {
    top: f32,
    bottom: f32,
    y: f32,
    first_group: bool,
    m: SettingsMetrics,
}

fn settings_group(c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor, label: &str) {
    cursor.y += if cursor.first_group { 2.0 } else { 18.0 };
    cursor.first_group = false;
    let size = paint::type_scale::CAPTION;
    let base = paint::baseline(cursor.y, 16.0, size);
    let label_w = spaced_text(
        c.ui,
        label,
        x + 2.0,
        base,
        size,
        2.0,
        theme::get().ACCENT_BRIGHT,
    );
    c.ui.fill_rect(
        x + 2.0 + label_w + 10.0,
        cursor.y + 8.0,
        (w - 4.0 - label_w - 10.0).max(0.0),
        1.0,
        theme::get().accent(0.22),
    );
    cursor.y += 17.0;
}

fn settings_toggle(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    label: &str,
    on: bool,
    action: Action,
) {
    let m = cursor.m;
    let h = m.toggle_row_h();
    let y = cursor.y;
    let hover = c.hovered(x, y, w, h);
    settings_card_box(c, x, y, w, h, hover);
    c.ui.text_semibold(
        label,
        x + m.pad_x,
        paint::baseline(y, h, m.fs),
        m.fs,
        theme::get().TEXT_HEAD,
    );
    settings_switch(c, x + w - m.pad_x - 38.0, y + (h - 22.0) / 2.0, label, on);
    c.hit(x, y, w, h, action);
    cursor.y += h + m.gap;
}

fn settings_toggle_hint(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    label: &str,
    hint: &str,
    on: bool,
    action: Action,
) {
    let m = cursor.m;
    let h = m.hinted_row_h();
    let y = cursor.y;
    let hover = c.hovered(x, y, w, h);
    settings_card_box(c, x, y, w, h, hover);
    let title_h = m.title * 1.45;
    c.ui.text_semibold(
        label,
        x + m.pad_x,
        paint::baseline(y + m.pad_y, title_h, m.title),
        m.title,
        theme::get().TEXT_HEAD,
    );
    c.ui.text(
        hint,
        x + m.pad_x,
        paint::baseline(y + m.pad_y + title_h + 3.0, m.hint * 1.45, m.hint),
        m.hint,
        theme::get().TEXT_DIM,
        false,
    );
    settings_switch(c, x + w - m.pad_x - 38.0, y + (h - 22.0) / 2.0, label, on);
    c.hit(x, y, w, h, action);
    cursor.y += h + m.gap;
}

fn settings_switch(c: &mut Canvas, x: f32, y: f32, label: &str, on: bool) {
    let target = if on { 1.0 } else { 0.0 };
    let t = anim::to(anim::key("switch") ^ anim::key(label), target, target, 20.0);
    let p = theme::get();
    if t > 0.01 {
        c.ui.fill_round(x - 3.0, y - 3.0, 44.0, 28.0, 14.0, p.accent(0.14 * t));
    }
    let track = screens::mix(themed_alpha(0.20), p.ACCENT, t);
    c.ui.fill_round(x, y, 38.0, 22.0, 11.0, track);
    let thumb = screens::mix(
        theme::get().TEXT_HEAD,
        theme::readable_on(theme::get().ACCENT),
        t,
    );
    c.ui.fill_round(x + 3.0 + 16.0 * t, y + 3.0, 16.0, 16.0, 8.0, thumb);
}

fn settings_select_box(c: &mut Canvas, x: f32, y: f32, w: f32, value: &str, m: SettingsMetrics) {
    let hover = c.hovered(x, y, w, m.ctl);
    c.ui.fill_round(
        x,
        y,
        w,
        m.ctl,
        10.0,
        if hover {
            settings_card_hover_fill()
        } else {
            theme::get().INPUT_SOFT
        },
    );
    c.ui.stroke_round(
        x,
        y,
        w,
        m.ctl,
        10.0,
        1.0,
        if hover {
            theme::get().accent(0.55)
        } else {
            settings_line()
        },
    );
    let fs = m.fs.max(11.0).min(m.ctl - 8.0);
    let text = c.ui.truncate(value, w - 12.0 - 30.0, fs, true);
    c.ui.text_semibold(
        &text,
        x + 12.0,
        paint::baseline(y, m.ctl, fs),
        fs,
        theme::get().TEXT_HEAD,
    );

    let caret = x + w - 11.0 - 10.0;
    let cy = y + (m.ctl - 6.0) / 2.0;
    c.ui.fill_triangle(
        (caret, cy),
        (caret + 10.0, cy),
        (caret + 5.0, cy + 6.0),
        theme::get().TEXT_DIM,
    );
}

fn settings_option(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    label: &str,
    value: &str,
    setting: super::Setting,
    title_style: bool,
) {
    settings_option_hint(c, x, w, cursor, label, None, value, setting, title_style);
}

#[allow(clippy::too_many_arguments)]
fn settings_option_hint(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    label: &str,
    hint: Option<&str>,
    value: &str,
    setting: super::Setting,
    title_style: bool,
) {
    let m = cursor.m;
    let h = if hint.is_some() {
        m.hinted_row_h()
    } else {
        m.control_row_h()
    };
    let y = cursor.y;
    let hover = c.hovered(x, y, w, h);
    settings_card_box(c, x, y, w, h, hover);
    let label_w = if title_style {
        c.ui.width_semibold(label, m.fs)
    } else {
        c.ui.width(label, m.fs, false)
    };
    let title_h = m.title * 1.45;
    let baseline_y = if hint.is_some() {
        paint::baseline(y + m.pad_y, title_h, m.title)
    } else {
        paint::baseline(y, h, m.fs)
    };
    if title_style {
        c.ui.text_semibold(label, x + m.pad_x, baseline_y, m.fs, theme::get().TEXT_HEAD);
    } else {
        c.ui.text(
            label,
            x + m.pad_x,
            baseline_y,
            m.fs,
            theme::get().TEXT_MID,
            false,
        );
    }
    if let Some(hint) = hint {
        c.ui.text(
            hint,
            x + m.pad_x,
            paint::baseline(y + m.pad_y + title_h + 3.0, m.hint * 1.45, m.hint),
            m.hint,
            theme::get().TEXT_DIM,
            false,
        );
    }
    let max_w = (w - m.pad_x * 2.0 - label_w - 20.0).max(120.0);
    let select_w = (c.ui.width_semibold(value, m.fs) + 44.0).clamp(120.0, max_w.min(280.0));
    let sx = x + w - m.pad_x - select_w;
    let sy = y + (h - m.ctl) / 2.0;
    settings_select_box(c, sx, sy, select_w, value, m);
    let options = setting_options(setting);
    let selected = options
        .iter()
        .position(|option| option == value || format!("{option}%") == value)
        .unwrap_or(0);
    let actions = (0..options.len())
        .map(|index| Action::SetSettingIndex(setting, index))
        .collect();
    c.hit(
        sx,
        sy,
        select_w,
        m.ctl,
        Action::OpenSelect {
            options,
            actions,
            selected,
        },
    );
    cursor.y += h + m.gap;
}

fn settings_fake_ping_row(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    shell: &Shell,
) {
    let m = cursor.m;
    let h = m.control_row_h();
    let y = cursor.y;
    let hover = c.hovered(x, y, w, h);
    settings_card_box(c, x, y, w, h, hover);
    c.ui.text(
        "Ping falso",
        x + m.pad_x,
        paint::baseline(y, h, m.fs),
        m.fs,
        theme::get().TEXT_MID,
        false,
    );

    let clear_w = if shell.fake_ping.is_some() { 22.0 } else { 0.0 };
    let field_w = 170.0f32.min((w - m.pad_x * 2.0 - 60.0).max(90.0));
    let field_x = x + w - m.pad_x - clear_w - field_w;
    let field_y = y + (h - m.ctl) / 2.0;
    let focused =
        super::text_edit::active_field() == super::text_edit::Field::from_focus(Focus::FakePing);
    c.ui.fill_round(
        field_x,
        field_y,
        field_w,
        m.ctl,
        9.0,
        theme::get().INPUT_SOFT,
    );
    c.ui.stroke_round(
        field_x,
        field_y,
        field_w,
        m.ctl,
        9.0,
        1.0,
        if focused {
            theme::get().ACCENT
        } else {
            theme::get().accent(0.26)
        },
    );
    super::text_edit::draw(
        c.ui,
        super::text_edit::Field::FakePing,
        Rect::new(field_x, field_y, field_w, m.ctl),
        &shell.fake_ping_input,
        m.fs,
        8.,
        Some("Ping falso"),
        theme::get().TEXT,
        focused,
    );
    c.hit(
        field_x,
        field_y,
        field_w,
        m.ctl,
        Action::Focus(Focus::FakePing),
    );

    if clear_w > 0.0 {
        let cx = x + w - m.pad_x - clear_w;
        c.ui.text(
            "×",
            cx,
            paint::baseline(field_y, m.ctl, 16.0),
            16.0,
            theme::get().RED_A,
            false,
        );
        c.hit(cx, field_y, clear_w, m.ctl, Action::ClearFakePing);
    }
    cursor.y += h + m.gap;
}

fn settings_button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fs: f32,
    label: &str,
    action: Action,
    ghost: bool,
) {
    let hover = c.hovered(x, y, w, h);
    let text_w = c.ui.width_semibold(label, fs);
    if ghost {
        if hover {
            c.ui.fill_round(
                x,
                y,
                w,
                h,
                9.0,
                Color::new(220.0 / 255.0, 80.0 / 255.0, 80.0 / 255.0, 0.14),
            );
        }
        c.ui.text_semibold(
            label,
            x + (w - text_w) / 2.0,
            paint::baseline(y, h, fs),
            fs,
            theme::get().RED_A,
        );
    } else {
        c.ui.fill_round(
            x,
            y,
            w,
            h,
            9.0,
            if hover {
                theme::get().accent(0.14)
            } else {
                settings_card_hover_fill()
            },
        );
        c.ui.stroke_round(
            x,
            y,
            w,
            h,
            9.0,
            1.0,
            if hover {
                theme::get().accent(0.42)
            } else {
                settings_line()
            },
        );
        c.ui.text_semibold(
            label,
            x + (w - text_w) / 2.0,
            paint::baseline(y, h, fs),
            fs,
            theme::get().TEXT_HEAD,
        );
    }
    c.hit(x, y, w, h, action);
}

fn settings_media_row(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    title: &str,
    hint: &str,
    buttons: &[(&str, Action, bool)],
    thumbnail: bool,
    center_buttons: bool,
) -> Rect {
    let m = cursor.m;
    let title_h = m.title * 1.45;
    let text_h = if hint.is_empty() {
        title_h
    } else {
        title_h + 3.0 + m.hint * 1.45
    };
    let leading = if thumbnail { m.ctl + 9. } else { 0. };
    let button_width = |label: &str| c.ui.width_semibold(label, 12.5) + 28.;
    let buttons_w: f32 = buttons
        .iter()
        .map(|(label, _, _)| button_width(label) + 8.)
        .sum();
    let text_w =
        c.ui.width_semibold(title, m.title)
            .max(c.ui.width(hint, m.hint, false));
    let stacked = w - m.pad_x * 2. < leading + text_w + buttons_w;
    let header_h = text_h.max(m.ctl);
    let h = m.pad_y * 2. + header_h + if stacked { m.ctl + 6. } else { 0. };
    let y = cursor.y;
    settings_card_box(c, x, y, w, h, false);
    c.ui.text_semibold(
        title,
        x + m.pad_x + leading,
        paint::baseline(
            y + m.pad_y,
            if hint.is_empty() { header_h } else { title_h },
            m.title,
        ),
        m.title,
        theme::get().TEXT_HEAD,
    );
    if !hint.is_empty() {
        c.ui.text(
            hint,
            x + m.pad_x + leading,
            paint::baseline(y + m.pad_y + title_h + 3.0, m.hint * 1.45, m.hint),
            m.hint,
            theme::get().TEXT_DIM,
            false,
        );
    }
    let group_w = (buttons_w - if buttons.is_empty() { 0. } else { 8. }).max(0.);
    let mut bx = if center_buttons {
        x + (w - group_w) / 2. + group_w
    } else {
        x + w - m.pad_x
    };
    for (label, action, ghost) in buttons.iter().rev() {
        let bw = c.ui.width_semibold(label, 12.5) + 28.0;
        bx -= bw;
        let by = if stacked {
            y + h - m.pad_y - m.ctl
        } else {
            y + (h - m.ctl) / 2.
        };
        settings_button(c, bx, by, bw, m.ctl, m.fs, label, action.clone(), *ghost);
        bx -= 8.0;
    }
    cursor.y += h + m.gap;
    Rect::new(
        x + m.pad_x,
        y + m.pad_y + (header_h - m.ctl) / 2.,
        m.ctl,
        m.ctl,
    )
}

fn settings_nav_icon(c: &mut Canvas, index: usize, cx: f32, cy: f32, color: Color) {

    let icon = match index {
        SETTINGS_TAB_VIDEO => paint::svg_icon::VIDEO,
        SETTINGS_TAB_SOUND => paint::svg_icon::AUDIO,
        SETTINGS_TAB_INPUT => paint::svg_icon::CONTROL,
        SETTINGS_TAB_VISUALS => paint::svg_icon::VISUALES,
        SETTINGS_TAB_THEMES => paint::svg_icon::THEMES,
        SETTINGS_TAB_PROFILE => paint::svg_icon::PERFIL,
        SETTINGS_TAB_AUTH => paint::svg_icon::GENERIC,
        SETTINGS_TAB_OPTIM => paint::svg_icon::OPTIM,
        _ => paint::svg_icon::MISC,
    };
    c.ui.svg_icon(icon, cx, cy, 18.0, color);
}

fn settings_rect(width: f32, height: f32, header: bool) -> Rect {
    let top = if header { 58.0 } else { 18.0 };
    let bottom = 22.0;
    let side = width * 0.02;
    let available_h = (height - top - bottom).max(80.0);
    let w = 900.0_f32
        .min((width - side * 2.0).max(1.0))
        .max(280.0)
        .min(width);
    let h = 680.0_f32.min(available_h);
    let x = (width - w) / 2.0;
    let y = (top + (available_h - h) / 2.0).min((height - h).max(0.0));
    Rect::new(x, y, w, h)
}

pub fn settings_dialog(shell: &Shell, c: &mut Canvas) {
    let width = c.width();
    let height = c.height();
    let m = SettingsMetrics::new(shell.settings.density);
    let rect = settings_rect(width, height, screens::header_visible(shell));
    let x = rect.x;
    let y = rect.y + (1.0 - shell.dialog_alpha()) * 10.0;
    let w = rect.w;
    let h = rect.h;
    let radius = 20.0;
    let p = theme::get();
    c.ui.soft_shadow(x, y + 6., w, h, radius, 54., 22., Color::new(0., 0., 0., 0.52));
    if super::glass::enabled() {
        c.ui.glass_round(
            x,
            y,
            w,
            h,
            radius,
            p.PANEL3_A,
            p.accent(0.18),
        );
    } else {
        c.ui.fill_linear_grad_round(x, y, w, h, radius, 160., p.PANEL3_A, p.PANEL3_B);
        c.ui.stroke_round(x, y, w, h, radius, 1.2, p.accent(0.48));
    }
    c.ui.fill_hgrad(
        x + radius,
        y + 1.,
        (w - radius * 2.).max(0.),
        2.5,
        p.ACCENT_BRIGHT,
        p.accent(0.15),
    );
    let compact =
        w < 630.0 || h < 160.0 + SETTINGS_TABS.len() as f32 * (m.tab_h() + 2.0) + 54.0;
    let head_h = if compact { 45.0 } else { 70.0 };
    let nav_w = if compact { 0.0 } else { 202.0 };
    let nav_y = y + head_h;
    let nav_h = if compact { 34.0 } else { h - head_h };
    let tab = shell.settings.tab.min(SETTINGS_TABS.len() - 1);
    let title_y = if compact { y + 30. } else { y + 42. };
    c.ui.fill_round(x + 18., y + 17., 4., 30., 2., p.ACCENT_BRIGHT);
    c.ui.fill_round(x + 17., y + 16., 6., 32., 3., p.accent(0.22));
    c.ui.text("Ajustes", x + 32., title_y, 22., p.TEXT_HEAD, true);
    c.ui.fill_hgrad(x + 1., nav_y, w - 2., 1., p.accent(0.35), settings_line());
    let close = 30.;
    let cx = x + w - 13. - close;
    let cy = y + (head_h - close) / 2.;
    let hover = c.hovered(cx, cy, close, close);
    let (ink, dy) =
        screens::paint_button(c, cx, cy, close, close, screens::ButtonStyle::Flat, hover);
    c.ui.icon_centered(
        paint::icon::CANCEL,
        cx + close / 2.,
        paint::baseline(cy + dy, close, 13.),
        13.,
        ink,
    );
    c.hit(cx, cy, close, close, Action::CloseDialog);

    if !compact {
        c.ui.fill_round4(
            x,
            nav_y,
            nav_w,
            nav_h,
            [0., 0., 0., radius],
            p.strong(0.48),
        );
        c.ui.fill_rect(x + nav_w - 1., nav_y, 1., nav_h, settings_line());
    }
    let tab_w = if compact {
        (w - 12.) / SETTINGS_TABS.len() as f32
    } else {
        nav_w - 20.
    };
    let mut by = nav_y + 32.;
    for (index, label) in SETTINGS_TABS.iter().enumerate() {
        if !compact && matches!(index, 0 | 3 | 6) {
            if index > 0 {
                by += 27.;
            }
            let group = match index {
                0 => "JUEGO",
                3 => "PERSONALIZAR",
                _ => "SISTEMA",
            };
            spaced_text(c.ui, group, x + 21., by - 8., 10., 1.6, p.TEXT_DIM);
        }
        let bx = if compact {
            x + 6. + index as f32 * tab_w
        } else {
            x + 10.
        };
        let ty = if compact { nav_y + 2. } else { by };
        let bh = if compact { nav_h - 4. } else { m.tab_h() };
        let hover = c.hovered(bx, ty, tab_w, bh);
        let selected = index == tab;
        let t = anim::to(
            anim::key("settings-tab") ^ index as u64,
            0.,
            if selected {
                1.
            } else if hover {
                0.38
            } else {
                0.
            },
            18.,
        );
        if t > 0.001 {
            if selected {
                c.ui.fill_linear_grad_round(
                    bx,
                    ty,
                    tab_w,
                    bh,
                    9.,
                    90.,
                    p.accent(0.28 * t),
                    p.accent(0.10 * t),
                );
                c.ui.stroke_round(bx, ty, tab_w, bh, 9., 1.0, p.accent(0.45 * t));
            } else {
                c.ui.fill_round(bx, ty, tab_w, bh, 9., p.accent(0.16 * t));
            }
        }
        if selected {
            if compact {
                c.ui.fill_hgrad(
                    bx + 7.,
                    ty + bh - 2.,
                    tab_w - 14.,
                    2.,
                    p.ACCENT_BRIGHT,
                    p.accent(0.2),
                );
            } else {
                c.ui.fill_round(bx, ty + 5., 3.5, bh - 10., 1.75, p.ACCENT_BRIGHT);
                c.ui.fill_round(bx - 1., ty + 5., 6., bh - 10., 3., p.accent(0.22));
            }
        }
        let ink = if selected {
            p.ACCENT_BRIGHT
        } else if hover {
            p.TEXT_HEAD
        } else {
            p.TEXT_DIM
        };
        settings_nav_icon(
            c,
            index,
            if compact { bx + tab_w / 2. } else { bx + 21. },
            ty + bh / 2.,
            ink,
        );
        if !compact {
            c.ui.text_semibold(label, bx + 41., paint::baseline(ty, bh, 13.), 13., ink);
        }
        c.hit(bx, ty, tab_w, bh, Action::SettingsTab(index));
        by += bh + 2.;
    }

    let main_x = x + nav_w;
    let main_y = if compact { nav_y + nav_h } else { nav_y };
    let main_w = w - nav_w;
    let main_h = (y + h - main_y).max(0.);
    let pad = if compact { 10. } else { 22. };
    let content_x = main_x + pad;
    let content_w = main_w - pad * 2.;
    let hits_before_clip = c.hits.len();
    c.ui.clip(Rect::new(main_x, main_y, main_w, main_h));
    c.ui.fill_vgrad(main_x, main_y, main_w, 90., p.accent(0.08), Color::new(0., 0., 0., 0.));
    let mut cursor = SettingsCursor {
        top: main_y,
        bottom: main_y + main_h,
        y: main_y + 12.0 - shell.settings_scroll,
        first_group: true,
        m,
    };
    match shell.settings.tab {
        SETTINGS_TAB_VIDEO => settings_video_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_SOUND => settings_sound_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_INPUT => settings_input_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_VISUALS => settings_visuals_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_THEMES => settings_themes_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_PROFILE => settings_profile_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_AUTH => settings_auth_tab(shell, c, content_x, content_w, &mut cursor),
        SETTINGS_TAB_OPTIM => settings_optim_tab(shell, c, content_x, content_w, &mut cursor),
        _ => settings_misc_tab(shell, c, content_x, content_w, &mut cursor),
    }
    let limit = (cursor.y + shell.settings_scroll + 12.0 - main_y - main_h).max(0.0);
    shell.settings_scroll_limit.set(limit);
    super::scrollbar::paint(
        c,
        super::scrollbar::Surface::Settings,
        Rect::new(main_x + main_w - 9., main_y, 8., main_h),
        shell.settings_scroll,
        limit,
        p.accent(0.48),
    );
    c.ui.unclip();

    let mut index = hits_before_clip;
    while index < c.hits.len() {
        let rect = c.hits[index].rect;
        let left = rect.x.max(main_x);
        let top = rect.y.max(main_y);
        let right = (rect.x + rect.w).min(main_x + main_w);
        let bottom = (rect.y + rect.h).min(main_y + main_h);
        if right <= left || bottom <= top {
            c.hits.remove(index);
            continue;
        }
        c.hits[index].rect = Rect::new(left, top, right - left, bottom - top);
        index += 1;
    }

    if shell.settings.press_key.is_some() {

        let prompt = "Press a key";
        let tw = c.ui.width_semibold(prompt, 16.);
        let (pw, ph) = ((tw + 68.).min(w), 64_f32.min(h));
        let (px, py) = (x + (w - pw) / 2., y + (h - ph) / 2.);
        c.ui.fill_rect(x, y, w, h, Color::new(0., 0., 0., 0.62));
        c.ui.fill_linear_grad_round(px, py, pw, ph, 16., 160., p.PANEL5_A, p.PANEL5_B);
        c.ui.stroke_round(px, py, pw, ph, 16., 1., p.accent(0.42));
        c.ui.text_semibold(
            prompt,
            x + (w - tw) / 2.,
            paint::baseline(py, ph, 16.),
            16.,
            p.TEXT_HEAD,
        );
        c.hit_blocker(x, y, w, h);
    }

    if tab == SETTINGS_TAB_THEMES && shell.settings.theme_sub == 1 {
        theme_editor::paint_preview(c, screens::header_visible(shell));
    }
}

fn settings_sound_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Sounds enabled",
        shell.sound_on,
        Action::ToggleSetting(super::Setting::SoundMain),
    );
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Chat sound enabled",
        shell.settings.sound_chat,
        Action::ToggleSetting(super::Setting::SoundChat),
    );
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Nick highlight sound enabled",
        shell.settings.sound_highlight,
        Action::ToggleSetting(super::Setting::SoundHighlight),
    );
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Crowd sound enabled",
        shell.settings.sound_crowd,
        Action::ToggleSetting(super::Setting::SoundCrowd),
    );
}

fn settings_video_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    let s = &shell.settings;
    settings_group(c, x, w, cursor, "PRESENTACIÓN");
    settings_option(
        c,
        x,
        w,
        cursor,
        "FPS Limit",
        s.fps_option().1,
        super::Setting::FpsLimit,
        true,
    );
    settings_group(c, x, w, cursor, "RENDIMIENTO Y FLUIDEZ");
    settings_option_hint(
        c,
        x,
        w,
        cursor,
        "Suavizado de movimiento",
        Some("Interpola la cámara entre frames para evitar saltos bruscos."),
        ["Instantáneo", "Suave", "Normal", "Cinemático"]
            [s.camera_smooth.min(3)],
        super::Setting::CameraSmooth,
        true,
    );
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Glassmorphism",
        s.glass,
        Action::ToggleSetting(super::Setting::Glass),
    );
    settings_group(c, x, w, cursor, "CANCHA");
    settings_option(
        c,
        x,
        w,
        cursor,
        "Viewport Mode",
        SETTINGS_VIEWMODES[s.viewmode.min(SETTINGS_VIEWMODES.len() - 1)],
        super::Setting::ViewMode,
        true,
    );
    settings_option(
        c,
        x,
        w,
        cursor,
        "Resolution scaling",
        SETTINGS_RES[s.res_scale.min(SETTINGS_RES.len() - 1)],
        super::Setting::ResScale,
        false,
    );
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Show chat indicators",
        s.show_indicators,
        Action::ToggleSetting(super::Setting::ShowIndicators),
    );
    settings_option(
        c,
        x,
        w,
        cursor,
        "Resolución del juego",
        SETTINGS_GAME_RES[s.game_res.min(SETTINGS_GAME_RES.len() - 1)],
        super::Setting::GameRes,
        true,
    );
    settings_group(c, x, w, cursor, "INTERFAZ");
    settings_option(
        c,
        x,
        w,
        cursor,
        "Densidad de la interfaz",
        SETTINGS_DENSITIES[s.density.min(SETTINGS_DENSITIES.len() - 1)],
        super::Setting::Density,
        true,
    );
    settings_option(
        c,
        x,
        w,
        cursor,
        "Fuente de texto",
        SETTINGS_FONTS[s.font.min(SETTINGS_FONTS.len() - 1)],
        super::Setting::Font,
        true,
    );
    settings_group(c, x, w, cursor, "CHAT");
    settings_option(
        c,
        x,
        w,
        cursor,
        "Tamaño del chat",
        SETTINGS_CHAT[s.chat_size.min(SETTINGS_CHAT.len() - 1)],
        super::Setting::ChatSize,
        true,
    );
    settings_option(
        c,
        x,
        w,
        cursor,
        "Opacidad del chat",
        &format!("{}%", s.chat_opacity),
        super::Setting::ChatOpacity,
        true,
    );
    settings_toggle(
        c,
        x,
        w,
        cursor,
        "Chat compacto",
        s.chat_compact,
        Action::ToggleSetting(super::Setting::ChatCompact),
    );
}

fn settings_input_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    let m = cursor.m;
    for (index, action_name) in INPUT_ACTIONS.iter().enumerate() {
        let h = m.pad_y * 2.0 + 25.0;
        let y = cursor.y;
        settings_card_box(c, x, y, w, h, false);
        let baseline_y = paint::baseline(y, h, m.fs);
        c.ui.text_semibold(
            action_name,
            x + m.pad_x,
            baseline_y,
            m.fs,
            theme::get().TEXT_SOFT,
        );
        let mut kx = x + m.pad_x + c.ui.width_semibold(action_name, m.fs).max(50.0) + 10.0;
        if let Some(keys) = shell.settings.bindings.get(index) {
            for key in keys {
                let label = key_label(key);
                let text_w = c.ui.width(&label, 13.0, false);
                let chip_w = 10.0 + text_w + 3.0 + 9.0;
                let chip_y = y + (h - 25.0) / 2.0;
                c.ui.fill_round(kx, chip_y, chip_w, 25.0, 7.0, theme::get().accent(0.14));
                c.ui.stroke_round(kx, chip_y, chip_w, 25., 7., 1., theme::get().accent(0.42));
                c.ui.text(
                    &label,
                    kx + 5.0,
                    paint::baseline(chip_y, 25.0, 13.0),
                    13.0,
                    theme::get().TEXT_HEAD,
                    false,
                );
                let mx = kx + chip_w - 9.5;
                let my = chip_y + 25.0 / 2.0;
                let arm = 3.0;
                c.ui.line(
                    mx - arm,
                    my - arm,
                    mx + arm,
                    my + arm,
                    1.2,
                    theme::get().RED_A,
                );
                c.ui.line(
                    mx + arm,
                    my - arm,
                    mx - arm,
                    my + arm,
                    1.2,
                    theme::get().RED_A,
                );
                c.hit(
                    kx,
                    chip_y,
                    chip_w,
                    25.0,
                    Action::RemoveBinding(index, key.clone()),
                );
                kx += chip_w + 4.0;
            }
        }
        let plus_cy = y + h / 2.0;
        c.ui.line(
            kx - 5.0,
            plus_cy,
            kx + 5.0,
            plus_cy,
            1.6,
            theme::get().ACCENT_BRIGHT,
        );
        c.ui.line(
            kx,
            plus_cy - 5.0,
            kx,
            plus_cy + 5.0,
            1.6,
            theme::get().ACCENT_BRIGHT,
        );
        c.hit(
            kx - 8.0,
            y + 8.0,
            24.0,
            h - 16.0,
            Action::BeginRebind(index),
        );
        cursor.y += h + m.gap;
    }
}

fn key_label(key: &str) -> String {
    match key {
        "ArrowUp" => "Up".into(),
        "ArrowDown" => "Down".into(),
        "ArrowLeft" => "Left".into(),
        "ArrowRight" => "Right".into(),
        "KeyW" => "W".into(),
        "KeyA" => "A".into(),
        "KeyS" => "S".into(),
        "KeyD" => "D".into(),
        "KeyX" => "X".into(),
        "Space" => "Space".into(),
        "ControlLeft" => "Ctrl".into(),
        "ControlRight" => "Ctrl".into(),
        "ShiftLeft" => "Shift".into(),
        "ShiftRight" => "Shift".into(),
        "Numpad0" => "Num 0".into(),
        other => other.strip_prefix("Key").unwrap_or(other).to_string(),
    }
}

fn settings_optim_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    let s = &shell.settings;
    for (label, on, setting) in [
        (
            "Líneas simplificadas",
            s.opt_lines,
            super::Setting::OptLines,
        ),
        (
            "Ocultar avatares y colores",
            s.opt_avatars,
            super::Setting::OptAvatars,
        ),
        (
            "Ocultar disco de posición",
            s.opt_disc,
            super::Setting::OptDisc,
        ),
        ("Ocultar nombres", s.opt_names, super::Setting::OptNames),
        ("Simplificar cancha", s.opt_field, super::Setting::OptField),
        ("Líneas rectas", s.opt_straight, super::Setting::OptStraight),
    ] {
        settings_toggle(c, x, w, cursor, label, on, Action::ToggleSetting(setting));
    }
}

fn settings_misc_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    let (code, name) = countries::index_of(&shell.country)
        .map(|index| {
            let (name, code, _, _) = countries::COUNTRIES[index];
            (code.to_string(), name.to_string())
        })
        .unwrap_or_else(|| (shell.country.clone(), shell.country.to_uppercase()));
    let _ = name;
    let m = cursor.m;
    let h = m.control_row_h();
    let y = cursor.y;
    settings_card_box(c, x, y, w, h, false);
    let label = "Detected location";
    c.ui.text(
        label,
        x + m.pad_x,
        paint::baseline(y, h, m.fs),
        m.fs,
        theme::get().TEXT_MID,
        false,
    );
    let mut fx = x + m.pad_x + c.ui.width(label, m.fs, false) + 12.0;
    c.ui.flag(&code, fx, y + (h - 11.0) / 2.0);
    fx += 16.0 + 12.0;
    c.ui.text(
        &code.to_uppercase(),
        fx,
        paint::baseline(y, h, m.fs),
        m.fs,
        theme::get().TEXT_HEAD,
        false,
    );
    cursor.y += h + m.gap;

    if let Some(index) = shell.settings.location_override {
        if let Some((override_name, override_code, _, _)) = countries::COUNTRIES.get(index) {
            let y = cursor.y;
            settings_card_box(c, x, y, w, h, false);
            let label = "Location override";
            c.ui.text(
                label,
                x + m.pad_x,
                paint::baseline(y, h, m.fs),
                m.fs,
                theme::get().TEXT_MID,
                false,
            );
            let mut fx = x + m.pad_x + c.ui.width(label, m.fs, false) + 12.0;
            c.ui.flag(override_code, fx, y + (h - 11.0) / 2.0);
            fx += 16.0 + 12.0;
            c.ui.text(
                &override_code.to_uppercase(),
                fx,
                paint::baseline(y, h, m.fs),
                m.fs,
                theme::get().TEXT_HEAD,
                false,
            );
            let _ = override_name;
            cursor.y += h + m.gap;
        }
    }

    let label = if shell.settings.location_override.is_some() {
        "Remove override"
    } else {
        "Override location"
    };
    let bw = c.ui.width_semibold(label, 12.5) + 28.0;
    let action = if shell.settings.location_override.is_some() {
        Action::ClearLocationOverride
    } else {
        Action::OpenDialog(Dialog::ChangeLocation)
    };
    settings_button(c, x, cursor.y, bw, m.ctl, m.fs, label, action, false);
    cursor.y += m.ctl + m.gap;
}

fn wrap_chars(c: &Canvas, text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        let mut candidate = current.clone();
        candidate.push(ch);
        if !current.is_empty() && c.ui.width(&candidate, size, false) > width {
            lines.push(std::mem::take(&mut current));
            current.push(ch);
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

fn auth_field_lines(c: &Canvas, width: f32, label: &str, value: &str, size: f32) -> usize {
    if c.ui.width_semibold(label, size) + c.ui.width(value, size, false) <= width {
        1
    } else {
        1 + wrap_chars(c, value, width, size).len()
    }
}

fn auth_field(
    c: &mut Canvas,
    x: f32,
    y: f32,
    width: f32,
    label: &str,
    value: &str,
    size: f32,
    line_h: f32,
    value_color: Color,
) -> f32 {
    let label_w = c.ui.width_semibold(label, size);
    if label_w + c.ui.width(value, size, false) <= width {
        c.ui.text_semibold(
            label,
            x,
            paint::baseline(y, line_h, size),
            size,
            theme::get().TEXT_MID,
        );
        c.ui.text(
            value,
            x + label_w,
            paint::baseline(y, line_h, size),
            size,
            value_color,
            false,
        );
        y + line_h
    } else {
        c.ui.text_semibold(
            label,
            x,
            paint::baseline(y, line_h, size),
            size,
            theme::get().TEXT_MID,
        );
        let mut ly = y + line_h;
        for line in wrap_chars(c, value, width, size) {
            c.ui.text(
                &line,
                x,
                paint::baseline(ly, line_h, size),
                size,
                value_color,
                false,
            );
            ly += line_h;
        }
        ly
    }
}

fn auth_button_rows(c: &Canvas, buttons: &[(&str, Action, bool)], inner_w: f32) -> usize {
    let mut rows = 1usize;
    let mut row_w = 0.0;
    for (index, (label, _, _)) in buttons.iter().enumerate() {
        let bw = c.ui.width_semibold(label, 12.5) + 28.0;
        let gap = if row_w > 0.0 { 8.0 } else { 0.0 };
        if index > 0 && row_w + gap + bw > inner_w {
            rows += 1;
            row_w = bw;
        } else {
            row_w += gap + bw;
        }
    }
    rows
}

fn auth_buttons_h(rows: usize, m: SettingsMetrics) -> f32 {
    rows as f32 * m.ctl + (rows.saturating_sub(1)) as f32 * 6.0
}

fn auth_draw_buttons(
    c: &mut Canvas,
    x: f32,
    w: f32,
    y: f32,
    m: SettingsMetrics,
    buttons: &[(&str, Action, bool)],
) {
    let mut bx = x + m.pad_x;
    let mut by = y;
    for (label, action, ghost) in buttons {
        let bw = c.ui.width_semibold(label, 12.5) + 28.0;
        if bx > x + m.pad_x && bx + bw > x + w - m.pad_x {
            bx = x + m.pad_x;
            by += m.ctl + 6.0;
        }
        settings_button(c, bx, by, bw, m.ctl, m.fs, label, action.clone(), *ghost);
        bx += bw + 8.0;
    }
}

fn auth_add_button(c: &mut Canvas, x: f32, y: f32, size: f32, enabled: bool) {
    let hover = enabled && c.hovered(x, y, size, size);
    let p = theme::get();
    c.ui.fill_round(
        x,
        y,
        size,
        size,
        9.0,
        if hover { p.accent(0.18) } else { p.INPUT_SOFT },
    );
    c.ui.stroke_round(
        x,
        y,
        size,
        size,
        9.0,
        1.0,
        if hover {
            p.accent(0.55)
        } else {
            settings_line()
        },
    );
    let ink = if enabled {
        if hover {
            p.ACCENT_BRIGHT
        } else {
            p.TEXT_HEAD
        }
    } else {
        p.TEXT_DIM
    };
    c.ui.icon_centered(
        paint::icon::PLUS,
        x + size / 2.0,
        paint::baseline(y, size, 14.0),
        14.0,
        ink,
    );
    if enabled {
        c.hit(x, y, size, size, Action::NewAuthProfile);
    }
}

fn auth_input(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    fs: f32,
    text: &str,
    placeholder: &str,
    focus: Focus,
) {
    let field = super::text_edit::Field::from_focus(focus);
    let focused = field.is_some() && super::text_edit::active_field() == field;
    c.ui.fill_round(x, y, w, h, 9.0, theme::get().INPUT_SOFT);
    c.ui.stroke_round(
        x,
        y,
        w,
        h,
        9.0,
        1.0,
        if focused {
            theme::get().ACCENT
        } else {
            settings_line()
        },
    );
    if let Some(field) = field {
        super::text_edit::draw(
            c.ui,
            field,
            Rect::new(x, y, w, h),
            text,
            fs,
            8.,
            Some(placeholder),
            theme::get().TEXT,
            focused,
        );
    }
    c.hit(x, y, w, h, Action::Focus(focus));
}

fn settings_auth_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    let m = cursor.m;
    settings_group(c, x, w, cursor, "PERFILES DE AUTH");

    let row_h = m.ctl;
    let y = cursor.y;
    let count = shell.auth_profiles.list.len();
    let hint = format!(
        "{count}/{} perfiles · el perfil activo define tus ajustes",
        crate::content::auth::MAX_PROFILES
    );
    c.ui.text(
        &c.ui.truncate(&hint, (w - m.pad_x * 2.0 - 44.0).max(0.0), m.hint, false),
        x + m.pad_x,
        paint::baseline(y, row_h, m.hint),
        m.hint,
        theme::get().TEXT_DIM,
        false,
    );
    auth_add_button(
        c,
        x + w - m.pad_x - row_h,
        y,
        row_h,
        count < crate::content::auth::MAX_PROFILES && shell.auth_editor.is_none(),
    );
    cursor.y += row_h + m.gap;

    if let Some(editor) = shell.auth_editor.as_ref() {
        if editor.id.is_none() {
            auth_editor_card(c, x, w, cursor, shell, editor);
        }
    }

    for profile in &shell.auth_profiles.list {
        let editing = shell
            .auth_editor
            .as_ref()
            .is_some_and(|editor| editor.id.as_deref() == Some(profile.id.as_str()));
        if editing {
            if let Some(editor) = shell.auth_editor.as_ref() {
                auth_editor_card(c, x, w, cursor, shell, editor);
            }
        } else {
            auth_profile_card(c, x, w, cursor, shell, profile);
        }
    }
}

fn auth_profile_card(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    shell: &Shell,
    profile: &crate::content::auth::AuthProfile,
) {
    let m = cursor.m;
    let inner_w = w - m.pad_x * 2.0;
    let size = m.hint;
    let line_h = size * 1.55;
    let active = shell.auth_profiles.active == profile.id;
    let multiple = shell.auth_profiles.list.len() > 1;
    let public = if profile.id.is_empty() {
        "—"
    } else {
        profile.id.as_str()
    };
    let private = if profile.key.is_empty() {
        "Sin clave"
    } else {
        profile.key.as_str()
    };
    let name_label = "Nombre: ";
    let public_label = "PUBLIC ID: ";
    let private_label = "PRIVATE KEY (no compartir a nadie): ";
    let text_lines = auth_field_lines(c, inner_w, name_label, &profile.name, size)
        + auth_field_lines(c, inner_w, public_label, public, size)
        + auth_field_lines(c, inner_w, private_label, private, size);

    let header_h = m.ctl;
    let buttons: &[(&str, Action, bool)] = &[
        ("Copiar", Action::CopyAuthProfile(profile.id.clone()), false),
        ("Editar", Action::EditAuthProfile(profile.id.clone()), false),
        (
            "Navegador",
            Action::BrowserAuthProfile(profile.id.clone()),
            false,
        ),
        (
            "Generar nueva",
            Action::GenerateAuthProfile(profile.id.clone()),
            true,
        ),
    ];
    let rows = auth_button_rows(c, buttons, inner_w);
    let h = m.pad_y * 2.0
        + header_h
        + 4.0
        + text_lines as f32 * line_h
        + 8.0
        + auth_buttons_h(rows, m);
    let y = cursor.y;
    settings_card_box(c, x, y, w, h, false);

    let hy = y + m.pad_y;
    c.ui.text_semibold(
        if active { "PERFIL ACTIVO" } else { "PERFIL" },
        x + m.pad_x,
        paint::baseline(hy, header_h, m.title),
        m.title,
        if active {
            theme::get().ACCENT_BRIGHT
        } else {
            theme::get().TEXT_DIM
        },
    );

    if multiple {
        let switch_w = 38.0;
        let switch_x = x + w - m.pad_x - switch_w;
        let switch_y = hy + (header_h - 22.0) / 2.0;
        settings_switch(c, switch_x, switch_y, &profile.id, active);
        c.hit(
            switch_x,
            switch_y - 4.0,
            switch_w,
            30.0,
            Action::ActivateAuthProfile(profile.id.clone()),
        );

        let x_size = 18.0;
        let x_x = switch_x - 10.0 - x_size;
        let x_y = hy + (header_h - x_size) / 2.0;
        let hover = c.hovered(x_x, x_y, x_size, x_size);
        c.ui.icon_centered(
            paint::icon::CANCEL,
            x_x + x_size / 2.0,
            paint::baseline(x_y, x_size, 12.0),
            12.0,
            if hover {
                theme::get().RED_A
            } else {
                theme::get().TEXT_DIM
            },
        );
        c.hit(
            x_x - 2.0,
            x_y - 2.0,
            x_size + 4.0,
            x_size + 4.0,
            Action::DeleteAuthProfile(profile.id.clone()),
        );
    }

    let mut ty = hy + header_h + 4.0;
    ty = auth_field(
        c,
        x + m.pad_x,
        ty,
        inner_w,
        name_label,
        &profile.name,
        size,
        line_h,
        theme::get().TEXT_HEAD,
    );
    ty = auth_field(
        c,
        x + m.pad_x,
        ty,
        inner_w,
        public_label,
        public,
        size,
        line_h,
        if public == "—" {
            theme::get().TEXT_DIM
        } else {
            theme::get().TEXT_HEAD
        },
    );
    ty = auth_field(
        c,
        x + m.pad_x,
        ty,
        inner_w,
        private_label,
        private,
        size,
        line_h,
        if profile.key.is_empty() {
            theme::get().TEXT_DIM
        } else {
            theme::get().TEXT
        },
    );

    ty += 8.0;
    auth_draw_buttons(c, x, w, ty, m, buttons);
    cursor.y += h + m.gap;
}

fn auth_editor_card(
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
    shell: &Shell,
    editor: &AuthEditorState,
) {
    let m = cursor.m;
    let inner_w = w - m.pad_x * 2.0;
    let size = m.hint;
    let line_h = size * 1.55;
    let creating = editor.id.is_none();
    let public = shell
        .auth_key_input
        .trim()
        .trim_matches(|ch| ch == '"' || ch == '\'')
        .split('.')
        .nth(1)
        .filter(|segment| !segment.is_empty())
        .unwrap_or("—");
    let public_label = "PUBLIC ID: ";
    let public_lines = auth_field_lines(c, inner_w, public_label, public, size);

    let header_h = m.ctl;
    let buttons: &[(&str, Action, bool)] = &[
        ("Generar", Action::GenerateEditorAuth, false),
        ("Cancelar", Action::CancelAuthProfile, true),
        ("Guardar", Action::SaveAuthProfile, false),
    ];
    let rows = auth_button_rows(c, buttons, inner_w);
    let h = m.pad_y * 2.0
        + header_h
        + 4.0
        + line_h
        + m.ctl
        + 8.0
        + public_lines as f32 * line_h
        + 8.0
        + line_h
        + m.ctl
        + 8.0
        + auth_buttons_h(rows, m);
    let y = cursor.y;
    settings_card_box(c, x, y, w, h, true);

    let hy = y + m.pad_y;
    c.ui.text_semibold(
        if creating {
            "NUEVO PERFIL"
        } else {
            "EDITAR PERFIL"
        },
        x + m.pad_x,
        paint::baseline(hy, header_h, m.title),
        m.title,
        theme::get().ACCENT_BRIGHT,
    );

    let mut ty = hy + header_h + 4.0;
    c.ui.text_semibold(
        "Nombre",
        x + m.pad_x,
        paint::baseline(ty, line_h, size),
        size,
        theme::get().TEXT_MID,
    );
    ty += line_h;
    auth_input(
        c,
        x + m.pad_x,
        ty,
        inner_w,
        m.ctl,
        m.fs,
        &editor.name,
        "Nombre del perfil",
        Focus::AuthName,
    );
    ty += m.ctl + 8.0;

    ty = auth_field(
        c,
        x + m.pad_x,
        ty,
        inner_w,
        public_label,
        public,
        size,
        line_h,
        if public == "—" {
            theme::get().TEXT_DIM
        } else {
            theme::get().TEXT_HEAD
        },
    );
    ty += 8.0;

    c.ui.text_semibold(
        "Private key",
        x + m.pad_x,
        paint::baseline(ty, line_h, size),
        size,
        theme::get().TEXT_MID,
    );
    ty += line_h;
    auth_input(
        c,
        x + m.pad_x,
        ty,
        inner_w,
        m.ctl,
        m.fs,
        &shell.auth_key_input,
        "Pegá tu private key (idkey...)",
        Focus::AuthKey,
    );
    ty += m.ctl + 8.0;

    auth_draw_buttons(c, x, w, ty, m, buttons);
    cursor.y += h + m.gap;
}

fn settings_visuals_tab(
    shell: &Shell,
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
) {
    settings_group(c, x, w, cursor, "PERFIL");
    settings_media_row(
        c,
        x,
        w,
        cursor,
        "Avatar (imagen)",
        "",
        &[
            ("Subir imagen", Action::PickAvatar, false),
            (
                "Ajustar",
                Action::OpenImageEditor(crate::content::image_fit::ImageKind::Avatar),
                true,
            ),
            ("Quitar", Action::ClearAvatar, true),
        ],
        false,
        false,
    );
    profile::color_row(super::AccentTarget::Name, shell, c, x, w, cursor);

    settings_group(c, x, w, cursor, "PELOTA");
    settings_ball_row(c, x, w, cursor);

    settings_group(c, x, w, cursor, "AMBIENTE");
    settings_field_bg_row(c, x, w, cursor);
    settings_fake_ping_row(c, x, w, cursor, shell);
}

fn settings_ball_row(c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    use crate::content::ball_style::{self, BallMode};
    let m = cursor.m;
    let h = m.control_row_h();
    let y = cursor.y;
    let hover = c.hovered(x, y, w, h);
    settings_card_box(c, x, y, w, h, hover);
    let mode = BallMode::load();
    let thumb = m.ctl;
    let bx = x + m.pad_x;
    let cy = y + h / 2.;
    let upload = if mode == BallMode::Image {
        crate::content::image_data::saved_ball()
    } else {
        None
    };
    match (mode, upload) {
        (BallMode::Image, Some(tex)) => {
            draw_texture_ex(
                &tex,
                bx,
                cy - thumb / 2.,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(thumb, thumb)),
                    ..Default::default()
                },
            );
        }
        _ => {
            let fill = if mode == BallMode::Color {
                ball_style::color()
            } else {
                WHITE
            };
            draw_circle(bx + thumb / 2., cy, thumb / 2. - 1.5, fill);
            draw_circle_lines(bx + thumb / 2., cy, thumb / 2. - 1.5, 2.0, BLACK);
        }
    }
    let mut right = x + w - m.pad_x;
    if mode == BallMode::Image {
        for (label, action) in [
            ("Quitar", Action::ClearBallTexture),
            (
                "Ajustar",
                Action::OpenImageEditor(crate::content::image_fit::ImageKind::Ball),
            ),
        ] {
            let bw = c.ui.width_semibold(label, 12.5) + 28.;
            right -= bw;
            settings_button(c, right, cy - m.ctl / 2., bw, m.ctl, m.fs, label, action, true);
            right -= 8.;
        }
    }
    let label = mode.label();
    let labels: Vec<String> = BallMode::OPTIONS.iter().map(|m| m.label().into()).collect();
    let selected = BallMode::OPTIONS.iter().position(|m| *m == mode).unwrap_or(2);
    let sw = (c.ui.width_semibold(label, m.fs) + 44.0)
        .clamp(96.0, (right - x - m.pad_x * 3. - thumb - c.ui.width_semibold("Pelota", m.title) - 24.).max(96.));
    right -= sw;
    settings_select_box(c, right, cy - m.ctl / 2., sw, label, m);
    c.hit(
        right,
        cy - m.ctl / 2.,
        sw,
        m.ctl,
        Action::OpenSelect {
            options: labels,
            actions: (0..BallMode::OPTIONS.len())
                .map(Action::BallMode)
                .collect(),
            selected,
        },
    );
    if mode == BallMode::Color {
        right -= 8. + m.ctl * 0.72;
        let size = m.ctl * 0.72;
        c.ui.fill_round(right, cy - size / 2., size, size, 6., ball_style::color());
        c.ui.stroke_round(right, cy - size / 2., size, size, 6., 1., theme::get().accent(0.4));
        // Native dialog when the OS has one; otherwise a menu of preset colours.
        let action = if ball_style::native_picker_available() {
            Action::PickBallColor
        } else {
            let current = ball_style::color_hex();
            Action::OpenSelect {
                options: ball_style::PRESETS
                    .iter()
                    .map(|(name, _)| (*name).to_string())
                    .collect(),
                actions: (0..ball_style::PRESETS.len())
                    .map(Action::BallColorPreset)
                    .collect(),
                selected: ball_style::PRESETS
                    .iter()
                    .position(|(_, hex)| *hex == current)
                    .unwrap_or(0),
            }
        };
        c.hit(right, cy - size / 2., size, size, action);
    }
    c.ui.text_semibold(
        "Pelota",
        bx + thumb + 9.,
        paint::baseline(y, h, m.title),
        m.title,
        theme::get().TEXT_HEAD,
    );
    cursor.y += h + m.gap;
}

fn settings_field_bg_row(c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {
    use crate::content::field_bg::{self, Source};
    let active = field_bg::source();
    let hint = match active {
        Source::Stadium => String::new(),
        Source::Custom => "Imagen personalizada".to_owned(),
        Source::Preset(i) => format!("Cancha: {}", FIELD_PRESETS[i].1),
    };
    settings_media_row(
        c,
        x,
        w,
        cursor,
        "Fondo de cancha (imagen)",
        &hint,
        &[
            ("Subir imagen", Action::PickFieldBg, true),
            ("Quitar", Action::SelectFieldBg(0), true),
        ],
        false,
        false,
    );

    cursor.y += 10.0;
    let gap = 8.0;
    let min_w = 104.0;
    let tile_h = 74.0;
    let cols = (((w + gap) / (min_w + gap)).floor() as usize).max(1);
    let tile_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    for index in 0..=FIELD_PRESETS.len() {
        let col = index % cols;
        let row = index / cols;
        let tx = x + col as f32 * (tile_w + gap);
        let ty = cursor.y + row as f32 * (tile_h + gap);
        if ty > cursor.bottom || ty + tile_h < cursor.top {
            continue;
        }
        let selected = if index == 0 {
            active == Source::Stadium
        } else {
            active == Source::Preset(index - 1)
        };
        let hover = c.hovered(tx, ty, tile_w, tile_h);
        c.ui.fill_round(tx, ty, tile_w, tile_h, 9.0, settings_card_fill());
        if index > 0 {
            if let Some(texture) = crate::content::field_bg::thumbnail(index - 1) {
                draw_texture_ex(
                    texture,
                    tx,
                    ty,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(tile_w, tile_h)),
                        source: Some(cover_source(texture, tile_w, tile_h)),
                        ..Default::default()
                    },
                );
            }
        } else {
            c.ui.text_centered(
                "✕",
                tx + tile_w / 2.0,
                paint::baseline(ty, tile_h, 18.0),
                18.0,
                theme::get().TEXT_SOFT,
                false,
            );
        }
        c.ui.stroke_round(
            tx,
            ty,
            tile_w,
            tile_h,
            9.0,
            if selected { 2.0 } else { 1.0 },
            if selected {
                theme::get().ACCENT
            } else if hover {
                theme::get().accent(0.42)
            } else {
                settings_line()
            },
        );
        c.hit(tx, ty, tile_w, tile_h, Action::SelectFieldBg(index));
    }
    cursor.y += ((FIELD_PRESETS.len() + 1 + cols - 1) / cols) as f32 * (tile_h + gap);
}

fn settings_themes_tab(shell: &Shell, c: &mut Canvas, x: f32, w: f32, cursor: &mut SettingsCursor) {

    let tabs = ["Temas", "Personalizar", "GIFs"];
    let bar_h = 38.0;
    let bar_y = cursor.y;
    let mut total = 6.0;
    let widths: Vec<f32> = tabs
        .iter()
        .map(|label| c.ui.width_semibold(label, 12.0) + 28.0)
        .collect();
    for width in &widths {
        total += width + 2.0;
    }
    c.ui.fill_round(
        x,
        bar_y,
        total,
        bar_h,
        11.0,
        Color::new(0.0, 0.0, 0.0, 0.18),
    );
    c.ui.stroke_round(x, bar_y, total, bar_h, 11.0, 1.0, settings_line());
    let mut bx = x + 3.0;
    for (index, label) in tabs.iter().enumerate() {
        let bw = widths[index];
        let selected = shell.settings.theme_sub == index;
        let hover = c.hovered(bx, bar_y + 3.0, bw, bar_h - 6.0);
        if selected {
            c.ui.fill_round(
                bx,
                bar_y + 3.0,
                bw,
                bar_h - 6.0,
                8.0,
                theme::get().accent(0.14),
            );
        }
        let color = if selected {
            theme::get().TEXT_HEAD
        } else if hover {
            theme::get().TEXT_SOFT
        } else {
            theme::get().TEXT_DIM
        };
        c.ui.text_semibold(
            label,
            bx + (bw - c.ui.width_semibold(label, 12.0)) / 2.0,
            paint::baseline(bar_y + 3.0, bar_h - 6.0, 12.0),
            12.0,
            color,
        );
        c.hit(bx, bar_y + 3.0, bw, bar_h - 6.0, Action::ThemeSub(index));
        bx += bw + 2.0;
    }
    cursor.y += bar_h + 12.0;

    match shell.settings.theme_sub {
        0 => {
            let gap = 10.0;
            let min_w = 158.0;
            let cols = (((w + gap) / (min_w + gap)).floor() as usize).max(1);
            let card_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let card_h = 118.0;
            let themes = theme::all_themes();
            for (index, info) in themes.iter().enumerate() {
                let col = index % cols;
                let row = index / cols;
                let cx = x + col as f32 * (card_w + gap);
                let cy = cursor.y + row as f32 * (card_h + gap);
                let selected = info.id == theme::active_id();
                let hover = c.hovered(cx, cy, card_w, card_h);
                c.ui.fill_round(cx, cy, card_w, card_h, 12.0, settings_card_fill());
                c.ui.stroke_round(
                    cx,
                    cy,
                    card_w,
                    card_h,
                    12.0,
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        theme::get().ACCENT
                    } else if hover {
                        theme::get().accent(0.42)
                    } else {
                        settings_line()
                    },
                );
                let sx = cx + 8.0;
                let sy = cy + 8.0;
                let sw = card_w - 16.0;
                let sh = 64.0;
                c.ui.fill_round(sx, sy, sw, sh, 9.0, hex_color(&info.panel_b));
                c.ui.fill_round4(
                    sx,
                    sy,
                    sw * 0.24,
                    sh,
                    [9.0, 0.0, 0.0, 9.0],
                    hex_color(&info.panel_a),
                );
                c.ui.fill_rect(sx, sy, sw * 0.24, sh, Color::new(0.0, 0.0, 0.0, 0.22));

                c.ui.fill_round(
                    sx + sw * 0.32,
                    sy + 8.0,
                    (sw * 0.68 - 8.0).max(0.0),
                    9.0,
                    5.0,
                    hex_color(&info.accent),
                );
                c.ui.fill_round(
                    sx + sw * 0.32,
                    sy + sh - 21.0,
                    sw * 0.34,
                    13.0,
                    7.0,
                    hex_color(&info.accent),
                );
                for (offset, alpha) in [(25.0_f32, 0.40_f32), (33.0, 0.26)] {
                    c.ui.fill_round(
                        sx + sw * 0.32,
                        sy + offset,
                        sw * 0.56,
                        4.0,
                        2.0,
                        Color::new(0.5, 0.5, 0.5, alpha),
                    );
                }
                c.ui.text_semibold(
                    &info.name,
                    cx + 8.0,
                    paint::baseline(cy + 78.0, 20.0, 13.0),
                    13.0,
                    theme::get().TEXT_HEAD,
                );
                if selected {
                    c.ui.fill_round(
                        cx + card_w - 14.0 - 18.0,
                        cy + 14.0,
                        18.0,
                        18.0,
                        9.0,
                        theme::get().ACCENT,
                    );
                    c.ui.text_semibold(
                        "✓",
                        cx + card_w - 14.0 - 14.0,
                        paint::baseline(cy + 14.0, 18.0, 11.0),
                        11.0,
                        Color::new(0.04, 0.06, 0.05, 1.0),
                    );
                }
                c.hit(cx, cy, card_w, card_h, Action::SelectTheme(info.id.clone()));

                let edit_w = 50.0;
                let del_w = if info.custom { 24.0 } else { 0.0 };
                let tools_w = edit_w + if del_w > 0.0 { del_w + 6.0 } else { 0.0 };
                let tools_x = cx + card_w - 8.0 - tools_w;
                let tools_y = cy + 96.0;
                c.ui.fill_round(
                    tools_x,
                    tools_y,
                    edit_w,
                    18.0,
                    5.0,
                    theme::get().accent(0.12),
                );
                c.ui.stroke_round(
                    tools_x,
                    tools_y,
                    edit_w,
                    18.0,
                    5.0,
                    1.0,
                    theme::get().accent(0.34),
                );
                c.ui.text_semibold(
                    "Editar",
                    tools_x + edit_w / 2.0 - c.ui.width_semibold("Editar", 10.0) / 2.0,
                    paint::baseline(tools_y, 18.0, 10.0),
                    10.0,
                    theme::get().TEXT_SOFT,
                );
                c.hit(
                    tools_x,
                    tools_y,
                    edit_w,
                    18.0,
                    Action::ThemeEditor(ThemeEditorAction::Edit(info.id.clone())),
                );
                if info.custom {
                    let delete_x = tools_x + edit_w + 6.0;
                    c.ui.fill_round(
                        delete_x,
                        tools_y,
                        del_w,
                        18.0,
                        5.0,
                        theme::get().accent(0.12),
                    );
                    c.ui.stroke_round(
                        delete_x,
                        tools_y,
                        del_w,
                        18.0,
                        5.0,
                        1.0,
                        theme::get().accent(0.34),
                    );
                    let label = theme_editor::row_delete_label(&info.id);
                    c.ui.text_semibold(
                        label,
                        delete_x + del_w / 2.0 - c.ui.width_semibold(label, 10.0) / 2.0,
                        paint::baseline(tools_y, 18.0, 10.0),
                        10.0,
                        theme::get().TEXT_SOFT,
                    );
                    c.hit(
                        delete_x,
                        tools_y,
                        del_w,
                        18.0,
                        Action::ThemeEditor(ThemeEditorAction::DeleteRow(info.id.clone())),
                    );
                }
            }
            let rows = themes.len().div_ceil(cols) as f32;
            cursor.y += rows * (card_h + gap);
        }
        1 => {
            settings_media_row(
                c,
                x,
                w,
                cursor,
                "Personalizar tema",
                "",
                &[("Nuevo tema", Action::NewTheme, false)],
                false,
                false,
            );
            cursor.y += theme_editor::paint_editor(c, x, w, cursor.y);
        }
        _ => {

            settings_toggle(
                c,
                x,
                w,
                cursor,
                "Fondo animado",
                super::wallpaper::active().is_some(),
                Action::ToggleWallpaper,
            );

            cursor.y += 10.0;
            let gap = 10.0;
            let min_w = 150.0;
            let tile_h = 112.0;
            let cols = (((w + gap) / (min_w + gap)).floor() as usize).max(1);
            let tile_w = (w - gap * (cols as f32 - 1.0)) / cols as f32;
            let active = super::wallpaper::active();
            for index in 0..super::wallpaper::COUNT {
                let col = index % cols;
                let row = index / cols;
                let tx = x + col as f32 * (tile_w + gap);
                let ty = cursor.y + row as f32 * (tile_h + gap);
                let selected = active == Some(index);
                let hover = c.hovered(tx, ty, tile_w, tile_h);

                if ty > cursor.bottom || ty + tile_h < cursor.top {
                    continue;
                }
                if let Some(texture) = c.ui.wallpapers.borrow_mut().preview(index, get_time()) {
                    c.ui.draw_texture_round4(
                        &texture,
                        tx,
                        ty,
                        tile_w,
                        tile_h,
                        [12.0; 4],
                        Some(cover_source(&texture, tile_w, tile_h)),
                        WHITE,
                    );
                }
                c.ui.stroke_round(
                    tx,
                    ty,
                    tile_w,
                    tile_h,
                    12.0,
                    if selected { 2.0 } else { 1.0 },
                    if selected {
                        theme::get().ACCENT
                    } else if hover {
                        theme::get().accent(0.42)
                    } else {
                        settings_line()
                    },
                );

                if selected {
                    c.ui.fill_round(
                        tx + tile_w - 7.0 - 22.0,
                        ty + 7.0,
                        22.0,
                        22.0,
                        11.0,
                        theme::get().ACCENT,
                    );
                    c.ui.text_semibold(
                        "✓",
                        tx + tile_w - 7.0 - 16.0,
                        paint::baseline(ty + 7.0, 22.0, 11.0),
                        11.0,
                        Color::new(0.04, 0.06, 0.05, 1.0),
                    );
                }

                c.hit(tx, ty, tile_w, tile_h, Action::SelectWallpaper(index));
            }
            cursor.y += super::wallpaper::COUNT.div_ceil(cols) as f32 * (tile_h + gap);
        }
    }
}

fn settings_profile_tab(
    shell: &Shell,
    c: &mut Canvas,
    x: f32,
    w: f32,
    cursor: &mut SettingsCursor,
) {
    settings_group(c, x, w, cursor, "MI PERFIL");
    profile::color_row(super::AccentTarget::Card, shell, c, x, w, cursor);

    let banner_h = 132.;
    let avatar = 88.;
    let avatar_border = 4.;
    let gap = 8.;
    let left_w = w;
    let columns = (((w - 36. + gap) / (96. + gap)).floor() as usize).clamp(1, 6);
    let stat_h = 52.0;
    let stat_rows = (6 + columns - 1) / columns;
    let stats_h = stat_rows as f32 * stat_h + (stat_rows - 1) as f32 * gap;
    let avatar_bottom = banner_h - 48.0 + avatar;
    let stat_y_rel = avatar_bottom + 16.0;
    let card_h = stat_y_rel + stats_h + 68.0;
    let y = cursor.y;

    let (angle, a, b) = profile::colors(&shell.profile_color);
    c.ui.fill_linear_grad_round(x, y, w, card_h, 16., angle, a, b);
    c.ui.stroke_round(x, y, w, card_h, 16.0, 1.0, theme::get().accent(0.42));

    c.ui.fill_vgrad_round4(
        x,
        y,
        w,
        banner_h,
        [16.0, 16.0, 0.0, 0.0],
        theme::get().PANEL3_A,
        theme::get().PANEL3_B,
    );

    profile::banner_glow(c, x, y, w, banner_h);
    let media = profile::own_media();
    if let Some(t) = &media.banner {
        c.ui.draw_texture_round4(
            t,
            x,
            y,
            w,
            banner_h,
            [16., 16., 0., 0.],
            Some(cover_source(t, w, banner_h)),
            WHITE,
        );
    }
    profile_media_hit(c, Rect::new(x, y, w, banner_h), true, media.has_banner);

    c.ui.fill_vgrad(
        x,
        y + banner_h - 44.0,
        w,
        44.0,
        Color::new(0.0, 0.0, 0.0, 0.0),
        theme::get().with_alpha(theme::get().PANEL2_B, 0.92),
    );

    let ax = x + 18.0;
    let ay = y + banner_h - 48.0;
    let ring = avatar + avatar_border * 2.0;
    c.ui.fill_round(
        ax - avatar_border,
        ay - avatar_border,
        ring,
        ring,
        ring / 2.0,
        theme::get().PANEL2_A,
    );
    c.ui.fill_round(ax, ay, avatar, avatar, avatar / 2.0, theme::get().ACCENT);
    if let Some(texture) = media.avatar {
        draw_texture_ex(
            &texture,
            ax,
            ay,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(avatar, avatar)),
                ..Default::default()
            },
        );
    } else {
        let initial = shell
            .nickname
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        c.ui.text(
            &initial,
            ax + avatar / 2.0 - c.ui.width(&initial, 32.0, true) / 2.0,
            paint::baseline(ay, avatar, 32.0),
            32.0,
            theme::readable_on(theme::get().ACCENT),
            true,
        );
    }

    profile_media_hit(c, Rect::new(ax, ay, avatar, avatar), false, media.has_image);
    let name_x = ax + avatar + 16.0;
    let name_w = (left_w - 36.0 - (name_x - x)).max(60.0);
    let name = c.ui.truncate(
        if shell.nickname.is_empty() {
            "Sin nombre"
        } else {
            &shell.nickname
        },
        name_w,
        20.0,
        true,
    );
    c.ui.text(
        &name,
        name_x,
        paint::baseline(y + banner_h - 2.0, 23.0, 20.0),
        20.0,
        theme::get().TEXT_HEAD,
        true,
    );
    let uid = super::profile_uid();
    let sub = if uid.is_empty() {
        "Entrá a una sala para activar tu perfil".into()
    } else {
        format!("@{uid}")
    };
    c.ui.text_semibold(
        &c.ui.truncate_ref(&sub, name_w, 12., false),
        name_x,
        paint::baseline(y + banner_h + 24., 16., 12.),
        12.,
        theme::get().TEXT_DIM,
    );
    let stat = |f: fn(&crate::content::profiles::PandaStats) -> i64| f(&shell.stats).to_string();
    let stats = [
        ("Goles", stat(|s| s.g), theme::get().ACCENT_BRIGHT),
        ("Asistencias", stat(|s| s.a), theme::get().FOCUS),
        ("Autogoles", stat(|s| s.og), theme::get().GOLD),
        ("Partidos", stat(|s| s.m), theme::get().TEXT_HEAD),
        ("Victorias", stat(|s| s.w), theme::get().GREEN_A),
        ("Derrotas", stat(|s| s.l), theme::get().RED_A),
    ];
    let stat_w = (left_w - 36.0 - gap * (columns as f32 - 1.0)) / columns as f32;
    for (index, (label, value, color)) in stats.iter().enumerate() {
        let sx = x + 18.0 + (index % columns) as f32 * (stat_w + gap);
        let sy = y + stat_y_rel + (index / columns) as f32 * (stat_h + gap);
        c.ui.fill_round(sx, sy, stat_w, stat_h, 12.0, settings_card_fill());
        c.ui.stroke_round(sx, sy, stat_w, stat_h, 12.0, 1.0, settings_line());
        spaced_text(
            c.ui,
            &label.to_uppercase(),
            sx + 12.0,
            paint::baseline(sy + 10.0, 14.0, 10.0),
            10.0,
            0.8,
            theme::get().TEXT_DIM,
        );
        c.ui.text(
            value,
            sx + 12.0,
            paint::baseline(sy + 26.0, 20.0, 18.0),
            18.0,
            *color,
            true,
        );
    }

    let by = y + card_h - 50.;
    let bw = (w - 36.).min(266.);
    settings_button(
        c,
        x + (w - bw) / 2.,
        by,
        bw,
        34.,
        12.,
        "Reiniciar stats",
        Action::ResetOwnStats,
        false,
    );
    cursor.y += card_h + cursor.m.gap;
    settings_group(c, x, w, cursor, "RANKING");
    profile_rank(shell, c, x, w, cursor, &uid);
}
#[path = "settings_profile.rs"]
mod profile;
pub(super) use profile::{load_color, paint_name_tag, profile_overlay};
use profile::{profile_media_hit, profile_rank};

pub(super) const SELECT_ROW_H: f32 = 30.0;

pub(super) fn select_visible_rows(screen_height: f32) -> usize {
    ((screen_height - 64.0) / SELECT_ROW_H).floor().max(1.0) as usize
}

pub(super) fn draw_select_popup(c: &mut Canvas, select: &super::SelectState) {
    let width = c.width();
    let height = c.height();

    c.hit(0.0, 0.0, width, height, Action::CloseSelect);

    let fs = if select.rect.h <= 32.0 {
        12.0
    } else if select.rect.h <= 36.0 {
        13.0
    } else {
        14.0
    };
    let row_h = SELECT_ROW_H;
    let visible = select_visible_rows(height).min(select.options.len());
    if visible == 0 {
        return;
    }
    let menu_w = select.rect.w.max(220.0).min(380.0);
    let menu_h = visible as f32 * row_h + 10.0;
    let mut x = select.rect.x.min(width - menu_w - 8.0).max(8.0);
    let mut y = select.rect.y + select.rect.h + 3.0;
    if y + menu_h > height - 8.0 {
        y = select.rect.y - menu_h - 3.0;
    }
    y = y.max(8.0);
    if x < 8.0 {
        x = 8.0;
    }

    c.ui.shadow_rect(x, y, menu_w, menu_h, 12.0, 4.0, BLACK);
    c.ui.fill_round(x, y, menu_w, menu_h, 12.0, theme::get().PANEL4_A);
    c.ui.stroke_round(x, y, menu_w, menu_h, 12.0, 1.0, theme::get().accent(0.42));

    let first = select
        .scroll
        .min(select.options.len().saturating_sub(visible));
    for (row, index) in (first..first + visible).enumerate() {
        let option = &select.options[index];
        let ry = y + 4.0 + row as f32 * row_h;
        let hovered = c.hovered(x, ry, menu_w, row_h);
        if hovered || index == select.selected {
            c.ui.fill_round(
                x + 3.0,
                ry,
                menu_w - 6.0,
                row_h,
                6.0,
                if hovered {
                    theme::get().accent(0.28)
                } else {
                    theme::get().accent(0.12)
                },
            );
        }
        if index == select.selected {
            c.ui.text(
                "✓",
                x + 10.0,
                paint::baseline(ry, row_h, 12.0),
                12.0,
                theme::get().ACCENT,
                true,
            );
        }
        let label = c.ui.truncate(option, menu_w - 44.0, fs, false);
        c.ui.text(
            &label,
            x + 28.0,
            paint::baseline(ry, row_h, fs),
            fs,
            theme::get().TEXT_HEAD,
            false,
        );
        c.hit(x, ry, menu_w, row_h, Action::SelectOption(index));
    }
}
