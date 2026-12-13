use macroquad::prelude::*;

use super::paint::{self, Ui};
use super::screens::Canvas;
use super::theme::{self, Palette};
use super::Action;
use crate::content::player_cards::{self, FullDesign};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardFocus {
    Name,
    Country,
    Design,
    Position,
    Color1,
    Color2,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CardUiAction {
    Close,
    SetName(String),
    SetCountry(String),
    SetPosition(String),
    SetDesign(usize),
    SetColor1(String),
    SetColor2(String),

    SetIndex(String, usize),

    SetNumber(String, f64),

    SetOptionalColor(String, Option<String>),
    Randomize,
    Download,
    Save,
    Reset,
}

#[derive(Clone, Debug)]
pub struct CardViewState<'a> {
    pub visible: bool,
    pub editor: bool,

    pub export: bool,
    pub name: &'a str,
    pub country: &'a str,
    pub position: &'a str,
    pub stats: &'a crate::content::player_cards::CardStats,
    pub design: &'a FullDesign,
    pub design_index: usize,
    pub designs: &'a [&'a str],
    pub focus: CardFocus,
    pub notice: Option<&'a str>,
}

const CARD_W: f32 = 350.0;

const CARD_H: f32 = 531.0;
const CARD_RATIO: f32 = CARD_H / CARD_W;
const EDITOR_W: f32 = 780.0;
const EDITOR_H: f32 = 560.0;
const EDITOR_RADIUS: f32 = 16.0;

const SWATCHES: &[&str] = &[
    "#ebd98f", "#f2d778", "#886d4f", "#b9c0c4", "#eb6f1e", "#342067", "#1ea997", "#ffffff",
];

fn is_hex(s: &str) -> bool {
    let s = s.trim().trim_start_matches('#');
    s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn hex_color(value: &str) -> Color {
    let s = value.trim().trim_start_matches('#');
    if !is_hex(s) {
        return paint::rgb(0xeb, 0xd9, 0x8f);
    }
    let byte = |from: usize| -> u8 {
        std::str::from_utf8(&s.as_bytes()[from..from + 2])
            .ok()
            .and_then(|part| u8::from_str_radix(part, 16).ok())
            .unwrap_or(0)
    };
    paint::rgb(byte(0), byte(2), byte(4))
}

fn with_alpha(color: Color, a: f32) -> Color {
    Color::new(color.r, color.g, color.b, a.clamp(0.0, 1.0))
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        1.0,
    )
}

fn shade(color: Color, amount: i16) -> Color {
    let channel = |v: f32| -> f32 {
        let n = (v * 255.0).round() as i16 + amount;
        (n.clamp(0, 255) as f32) / 255.0
    };
    Color::new(channel(color.r), channel(color.g), channel(color.b), 1.0)
}

fn lum(color: Color) -> f32 {
    (0.2126 * color.r + 0.7152 * color.g + 0.0722 * color.b) / 1.0
}

fn fitted_size(ui: &Ui, text: &str, max_width: f32, size: f32) -> f32 {
    let mut size = size.max(7.0);
    while size > 7.0 && ui.width(text, size, true) > max_width {
        size -= 1.0;
    }
    size
}

fn cycle_index(current: usize, len: usize, delta: i32) -> usize {
    if len == 0 {
        return 0;
    }
    let n = len as i32;
    (current as i32 + delta).rem_euclid(n) as usize
}

fn initials(name: &str) -> String {
    let out: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect();
    if out.is_empty() {
        "??".to_string()
    } else {
        out.to_uppercase()
    }
}

fn bounded(value: i32, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (value.max(0) as usize).min(len - 1)
}

fn media_now(state: &CardViewState<'_>) -> f64 {
    let media = player_cards::computeAttrs(state.stats, Some(state.design.pos.as_str())).media;
    player_cards::clamp(player_cards::js_round(media), 1.0, 100.0)
}

fn base_design(state: &CardViewState<'_>) -> &'static player_cards::DesignDef {
    if state.design.des == "auto" {
        player_cards::tierFor(media_now(state))
    } else {
        player_cards::designOf(&state.design.des)
    }
}

fn design_label(design: &FullDesign) -> String {
    let def = player_cards::designOf(&design.des);
    format!("{} · {}", def.group, def.name)
}

fn auto_hint(state: &CardViewState<'_>) -> String {
    let media = media_now(state);
    format!(
        "Según la media ({}): {}.",
        media as i64,
        player_cards::tierFor(media).name
    )
}

fn effective_color(state: &CardViewState<'_>, field: &str) -> String {
    let design = state.design;
    let hex = |value: Option<&str>| value.filter(|color| is_hex(color)).map(str::to_string);
    match field {
        "ink" => hex(design.ink.as_deref())
            .unwrap_or_else(|| base_design(state).text.to_string()),
        "ink2" => hex(design.ink2.as_deref())
            .or_else(|| hex(design.ink.as_deref()))
            .unwrap_or_else(|| base_design(state).text.to_string()),
        "ab" => hex(design.ab.as_deref()).unwrap_or_else(|| "#d64545".to_string()),
        "ar" => hex(design.ar.as_deref()).unwrap_or_else(|| "#ffffff".to_string()),
        _ => String::new(),
    }
}

fn sanitized_name(name: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            if pending {
                out.push('_');
                pending = false;
            }
            out.push(ch);
        } else {
            pending = true;
        }
    }
    if pending {
        out.push('_');
    }
    if out.is_empty() {
        "jugador".to_string()
    } else {
        out
    }
}

fn draw_flag(c: &Canvas, code: &str, x: f32, y: f32, w: f32, h: f32) {
    let code = code.trim().to_uppercase();
    if code.len() != 2 || player_cards::countryName(&code).is_empty() {
        c.ui.fill_round(x, y, w, h, 3.0, Color::new(0.17, 0.19, 0.22, 1.0));
        return;
    }
    let (ox, oy) = super::flags::offset(&code);
    draw_texture_ex(
        &c.ui.flags,
        x,
        y,
        WHITE,
        DrawTextureParams {
            source: Some(Rect::new(-ox, -oy, 16.0, 11.0)),
            dest_size: Some(vec2(w, h)),
            ..Default::default()
        },
    );
}

pub fn draw_card(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, state: &CardViewState<'_>) {
    if w <= 4.0 || h <= 4.0 {
        return;
    }
    let palette = theme::get().clone();
    let p: &Palette = &palette;
    let ui: &Ui = c.ui;
    let u = w / CARD_W;
    let attrs = player_cards::computeAttrs(
        state.stats,
        Some(if state.design.pos.is_empty() {
            "MC"
        } else {
            state.design.pos.as_str()
        }),
    );

    let top = hex_color(&state.design.c1);
    let bottom = hex_color(&state.design.c2);
    let ink = state
        .design
        .ink
        .as_deref()
        .filter(|value| is_hex(value))
        .map(hex_color)
        .unwrap_or_else(|| {
            if lum(mix(top, bottom, 0.55)) > 0.52 {
                paint::rgb(0x14, 0x14, 0x14)
            } else {
                WHITE
            }
        });
    let ink2 = state
        .design
        .ink2
        .as_deref()
        .filter(|value| is_hex(value))
        .map(hex_color)
        .unwrap_or_else(|| with_alpha(ink, 0.72));
    let radius = 14.0 * u;

    if !state.export {
        for (offset, alpha) in [(8.0 * u, 0.06_f32), (4.0 * u, 0.10)] {
            ui.fill_round(
                x - offset,
                y + offset,
                w + offset * 2.0,
                h + offset * 2.0,
                radius + offset,
                p.strong(alpha),
            );
        }
    }

    ui.fill_vgrad_round(x, y, w, h, radius, shade(top, 26), bottom);
    ui.clip(Rect::new(x, y, w, h));
    ui.fill_hgrad(
        x,
        y,
        w,
        h * 0.42,
        with_alpha(WHITE, 0.16),
        with_alpha(WHITE, 0.0),
    );
    if state.design.pat > 0 && state.design.pat != 12 {
        let step = (26.0 * u).max(8.0);
        let mut offset = -h;
        while offset < w + h {
            ui.line(
                x + offset,
                y,
                x + offset + h * 0.55,
                y + h,
                1.0 * u,
                with_alpha(ink, 0.07),
            );
            offset += step;
        }
    }
    ui.fill_vgrad(
        x,
        y + h * 0.06,
        w,
        h * 0.44,
        Color::new(1.0, 1.0, 1.0, 0.0),
        with_alpha(WHITE, 0.05),
    );
    ui.fill_vgrad(
        x,
        y + h * 0.5,
        w,
        h * 0.5,
        Color::new(0.0, 0.0, 0.0, 0.0),
        Color::new(0.0, 0.0, 0.0, 0.30),
    );
    ui.unclip();

    let border = state
        .design
        .bd
        .as_deref()
        .filter(|value| is_hex(value))
        .map(hex_color)
        .unwrap_or_else(|| with_alpha(ink, 0.85));
    let bw = (state.design.bw as f32).clamp(1.0, 8.0) * u;
    ui.stroke_round(x, y, w, h, radius, bw.max(1.0), border);
    ui.stroke_round(
        x + 4.0 * u,
        y + 4.0 * u,
        w - 8.0 * u,
        h - 8.0 * u,
        radius * 0.85,
        1.0,
        with_alpha(ink, 0.22),
    );

    let col_x = x + w * 0.2;
    let media = attrs.media.clamp(1.0, 99.0) as i64;
    let media_text = media.to_string();
    let media_size = fitted_size(ui, &media_text, w * 0.21, h * 0.118);
    ui.text_centered(&media_text, col_x, y + h * 0.215, media_size, ink, true);

    let rule = |yy: f32| {
        ui.line(
            col_x - w * 0.1,
            yy,
            col_x + w * 0.1,
            yy,
            1.2 * u,
            with_alpha(ink, 0.4),
        );
    };

    let pos = state.design.pos.to_uppercase();
    let pos = if pos.is_empty() { "MC" } else { pos.as_str() };
    let pos_size = (h * 0.043).max(8.0);
    ui.text_centered(pos, col_x, y + h * 0.282, pos_size, ink, true);
    rule(y + h * 0.3);

    let fw = w * 0.135;
    let fh = fw * (2.0 / 3.0);
    let fy = y + h * 0.314;
    draw_flag(c, state.country, col_x - fw / 2.0, fy, fw, fh);
    ui.stroke_round(
        col_x - fw / 2.0,
        fy,
        fw,
        fh,
        3.0,
        1.0,
        Color::new(0.0, 0.0, 0.0, 0.35),
    );
    let country_code = state.country.trim().to_uppercase();
    let country_label = player_cards::countryName(&country_code);
    let country_label = if country_label.is_empty() {
        country_code.as_str()
    } else {
        country_label
    };
    let country_size = (h * 0.026).max(8.0);
    ui.text_centered(
        country_label,
        col_x,
        y + h * 0.39,
        fitted_size(ui, country_label, fw * 1.4, country_size),
        ink2,
        false,
    );
    rule(y + h * 0.404);

    if state.design.em < player_cards::EMBLEMS.len().saturating_sub(1) as i32 {
        ui.text_centered("★", col_x, y + h * 0.45, h * 0.038, ink, false);
    }

    let pcx = x + w * 0.615;
    let pcy = y + h * 0.31;
    let pr = w * 0.265 * (state.design.asz as f32 / 100.0).clamp(0.6, 1.15);
    let avatar_bg = state
        .design
        .ab
        .as_deref()
        .filter(|value| is_hex(value))
        .map(hex_color)
        .unwrap_or_else(|| paint::rgb(0xd6, 0x45, 0x45));
    let ring = state
        .design
        .ar
        .as_deref()
        .filter(|value| is_hex(value))
        .map(hex_color)
        .unwrap_or(WHITE);
    ui.fill_vgrad_round(
        pcx - pr,
        pcy - pr,
        pr * 2.0,
        pr * 2.0,
        pr,
        shade(avatar_bg, 30),
        shade(avatar_bg, -45),
    );
    ui.stroke_round(
        pcx - pr,
        pcy - pr,
        pr * 2.0,
        pr * 2.0,
        pr,
        3.0 * u,
        with_alpha(ring, 0.9),
    );
    ui.stroke_round(
        pcx - pr - 2.0 * u,
        pcy - pr - 2.0 * u,
        pr * 2.0 + 4.0 * u,
        pr * 2.0 + 4.0 * u,
        pr + 2.0 * u,
        1.6 * u,
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    let short = initials(state.name);
    let short_size = fitted_size(ui, &short, pr * 1.6, pr * 0.72);
    ui.text_centered(
        &short,
        pcx,
        pcy + short_size * 0.35,
        short_size,
        with_alpha(WHITE, 0.94),
        true,
    );

    let raw_name = if state.name.trim().is_empty() {
        "SIN NOMBRE"
    } else {
        state.name.trim()
    };
    let name = if state.design.ns == 0 {
        raw_name.to_uppercase()
    } else {
        raw_name.to_string()
    };
    let name_size = fitted_size(ui, &name, w * 0.72, h * 0.07);
    ui.text_centered(
        &name,
        x + w / 2.0,
        y + h * 0.595,
        name_size,
        state
            .design
            .ink2
            .as_deref()
            .filter(|value| is_hex(value))
            .map(hex_color)
            .unwrap_or(ink),
        true,
    );

    let sep_y = y + h * 0.664;
    ui.line(
        x + w * 0.17,
        sep_y,
        x + w * 0.47,
        sep_y,
        1.2 * u,
        with_alpha(ink, 0.45),
    );
    ui.line(
        x + w * 0.53,
        sep_y,
        x + w * 0.83,
        sep_y,
        1.2 * u,
        with_alpha(ink, 0.45),
    );
    ui.text_centered("★", x + w / 2.0, sep_y + h * 0.012, h * 0.035, ink, false);

    let rows = [0.72_f32, 0.783, 0.846];
    let pairs = [
        ("RIT", attrs.rit, "REG", attrs.reg),
        ("TIR", attrs.tir, "DEF", attrs.def),
        ("PAS", attrs.pas, "FÍS", attrs.fis),
    ];
    let num_size = h * 0.058;
    let lab_size = h * 0.04;
    for (row, (left_label, left_value, right_label, right_value)) in rows.iter().zip(pairs.iter()) {
        let baseline = y + h * (*row);
        stat_at(
            c,
            x + w * 0.295,
            baseline,
            *left_value,
            left_label,
            num_size,
            lab_size,
            ink,
            ink2,
        );
        stat_at(
            c,
            x + w * 0.705,
            baseline,
            *right_value,
            right_label,
            num_size,
            lab_size,
            ink,
            ink2,
        );
    }
    ui.line(
        x + w / 2.0,
        y + h * 0.68,
        x + w / 2.0,
        y + h * 0.878,
        1.2 * u,
        with_alpha(ink, 0.35),
    );

}

#[allow(clippy::too_many_arguments)]
fn stat_at(
    c: &Canvas,
    center_x: f32,
    baseline: f32,
    value: f64,
    label: &str,
    num_size: f32,
    lab_size: f32,
    ink: Color,
    ink2: Color,
) {
    let value = value.round() as i64;
    let number = value.to_string();
    let gap = 4.0;
    let number_w = c.ui.width(&number, num_size, true);
    let label_w = c.ui.width(label, lab_size, false);
    let start = center_x - (number_w + gap + label_w) / 2.0;
    c.ui.text(&number, start, baseline, num_size, ink, true);
    c.ui.text(
        label,
        start + number_w + gap,
        baseline,
        lab_size,
        ink2,
        false,
    );
}

pub fn draw_editor(c: &mut Canvas, state: &CardViewState<'_>) {
    if !state.visible {
        return;
    }
    let palette = theme::get().clone();
    let p: &Palette = &palette;

    c.hit_blocker(0., 0., c.width(), c.height());

    c.ui.fill_rect(
        0.0,
        0.0,
        c.width(),
        c.height(),
        p.with_alpha(p.STRONG_RGB, 0.86),
    );
    c.ui.fill_vgrad(
        0.0,
        c.height() * 0.12,
        c.width(),
        c.height() * 0.76,
        p.with_alpha(p.STRONG_RGB, 0.42),
        p.with_alpha(p.STRONG_RGB, 0.0),
    );

    let w = EDITOR_W.min((c.width() - 32.0).max(240.0));
    let h = EDITOR_H.min((c.height() - 32.0).max(320.0));
    let x = (c.width() - w) / 2.0;
    let y = (c.height() - h) / 2.0;

    for (offset, alpha) in [(18.0, 0.05_f32), (10.0, 0.07), (4.0, 0.10)] {
        c.ui.fill_round(
            x - offset,
            y + offset,
            w + offset * 2.0,
            h + offset * 2.0,
            EDITOR_RADIUS + offset,
            p.strong(alpha),
        );
    }
    c.ui.fill_vgrad_round(x, y, w, h, EDITOR_RADIUS, p.PANEL_A, p.PANEL_B);
    c.ui.stroke_round(x, y, w, h, EDITOR_RADIUS, 1.0, p.accent(0.28));
    c.ui.stroke_round(
        x + 1.0,
        y + 1.0,
        w - 2.0,
        h - 2.0,
        EDITOR_RADIUS - 1.0,
        1.0,
        Color::new(1.0, 1.0, 1.0, 0.05),
    );

    let head_x = x + 20.0;
    let head_w = w - 40.0;
    c.ui.text_semibold(
        "Editar carta de perfil",
        head_x,
        paint::baseline(y + 10.0, 21.0, 15.0),
        15.0,
        p.TEXT_HEAD,
    );
    c.ui.fill_rect(head_x, y + 37.0, head_w, 1.0, p.accent(0.14));
    let close_x = x + w - 20.0 - 30.0;
    let close_y = y + 9.0;
    let close_hover = c.hovered(close_x, close_y, 30.0, 24.0);
    c.ui.fill_round(
        close_x,
        close_y,
        30.0,
        24.0,
        8.0,
        if close_hover {
            p.accent(0.18)
        } else {
            p.accent(0.08)
        },
    );
    c.ui.stroke_round(
        close_x,
        close_y,
        30.0,
        24.0,
        8.0,
        1.0,
        Color::new(1.0, 1.0, 1.0, 0.12),
    );
    c.ui.text_centered(
        "×",
        close_x + 15.0,
        paint::baseline(close_y, 24.0, 18.0),
        18.0,
        p.TEXT_MID,
        false,
    );
    c.hit(
        close_x,
        close_y,
        30.0,
        24.0,
        Action::PlayerCard(CardUiAction::Close),
    );

    let gap = 20.0;
    let left_w = (w - 40.0 - gap) * 0.36;
    let right_w = w - 40.0 - gap - left_w;
    let left_x = head_x;
    let right_x = left_x + left_w + gap;
    let body_y = y + 52.0;

    draw_preview_column(c, state, left_x, body_y, left_w, h - 68.0, p);
    draw_fields_column(c, state, right_x, body_y, right_w, p);

    if let Some(notice) = state.notice {
        if !notice.trim().is_empty() {
            let ny = y + h - 34.0;
            c.ui.fill_round(head_x, ny, head_w, 24.0, 8.0, p.accent(0.10));
            c.ui.stroke_round(head_x, ny, head_w, 24.0, 8.0, 1.0, p.accent(0.22));
            c.ui.text(
                &c.ui.truncate(notice, head_w - 20.0, 12.0, false),
                head_x + 10.0,
                paint::baseline(ny, 24.0, 12.0),
                12.0,
                p.NOTICE,
                false,
            );
        }
    }
}

fn draw_preview_column(
    c: &mut Canvas,
    state: &CardViewState<'_>,
    x: f32,
    y: f32,
    w: f32,
    _h: f32,
    p: &Palette,
) {
    let preview_w = w.min(180.0);
    let preview_h = preview_w * CARD_RATIO;
    let preview_x = x + (w - preview_w) / 2.0;
    draw_card(c, preview_x, y, preview_w, preview_h, state);

    let pos_y = y + preview_h + 10.0;
    let pos_upper = state.design.pos.to_uppercase();
    let current = player_cards::POSITIONS_UNIQUE
        .iter()
        .position(|value| value.eq_ignore_ascii_case(&pos_upper))
        .unwrap_or(0);
    let next = (current + 1) % player_cards::POSITIONS_UNIQUE.len();
    let prev =
        (current + player_cards::POSITIONS_UNIQUE.len() - 1) % player_cards::POSITIONS_UNIQUE.len();
    select_row(
        c,
        x,
        pos_y,
        w,
        "Posición",
        if pos_upper.is_empty() {
            "MC"
        } else {
            &pos_upper
        },
        state.focus == CardFocus::Position,
        CardUiAction::SetPosition(player_cards::POSITIONS_UNIQUE[prev].to_string()),
        CardUiAction::SetPosition(player_cards::POSITIONS_UNIQUE[next].to_string()),
        p,
    );

    let grid_y = pos_y + ROW + 6.0;
    let button_h = 26.0;
    let gap = 6.0;
    let cell_w = (w - gap) / 2.0;
    draw_button(
        c,
        x,
        grid_y,
        cell_w,
        button_h,
        "Aleatorio",
        ButtonKind::Secondary,
        CardUiAction::Randomize,
        p,
    );
    draw_button(
        c,
        x + cell_w + gap,
        grid_y,
        cell_w,
        button_h,
        "Restablecer",
        ButtonKind::Secondary,
        CardUiAction::Reset,
        p,
    );
    draw_button(
        c,
        x,
        grid_y + button_h + gap,
        w,
        button_h,
        "Descargar PNG",
        ButtonKind::Primary,
        CardUiAction::Download,
        p,
    );

    let field_y = grid_y + (button_h + gap) * 2.0 + 6.0;
    field_row(
        c,
        x,
        field_y,
        w,
        "Nombre",
        state.name,
        state.focus == CardFocus::Name,
        CardUiAction::SetName(state.name.to_string()),
        p,
    );
    let country_label = {
        let code = state.country.to_uppercase();
        let name = player_cards::countryName(&code);
        if name.is_empty() {
            code
        } else {
            format!("{code} · {name}")
        }
    };
    field_row(
        c,
        x,
        field_y + ROW,
        w,
        "País",
        &country_label,
        state.focus == CardFocus::Country,
        CardUiAction::SetCountry(state.country.to_string()),
        p,
    );
}

const ROW: f32 = 22.0;
const ROW_STEP: f32 = 24.0;

fn section_header(c: &Canvas, x: f32, y: f32, w: f32, title: &str, p: &Palette) -> f32 {
    c.ui.text_semibold(
        title,
        x + 1.0,
        paint::baseline(y, 17.0, 12.0),
        12.0,
        p.TEXT_MID,
    );
    c.ui.fill_rect(x, y + 17.0, w, 1.0, p.accent(0.14));
    20.0
}

#[allow(clippy::too_many_arguments)]
fn indexed_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    options: &[&str],
    current: i32,
    field: &str,
    p: &Palette,
) {
    let len = options.len();
    let index = bounded(current, len);
    let prev = cycle_index(index, len, -1);
    let next = cycle_index(index, len, 1);
    select_row(
        c,
        x,
        y,
        w,
        label,
        options[index],
        false,
        CardUiAction::SetIndex(field.to_string(), prev),
        CardUiAction::SetIndex(field.to_string(), next),
        p,
    );
}

fn draw_fields_column(
    c: &mut Canvas,
    state: &CardViewState<'_>,
    x: f32,
    y: f32,
    w: f32,
    p: &Palette,
) {
    let mut cy = y + section_header(c, x, y, w, "Diseño y colores", p);

    let label = design_label(state.design);
    select_row(
        c,
        x,
        cy,
        w,
        "Diseño",
        &label,
        state.focus == CardFocus::Design,
        CardUiAction::SetDesign(cycle_index(state.design_index, state.designs.len(), -1)),
        CardUiAction::SetDesign(cycle_index(state.design_index, state.designs.len(), 1)),
        p,
    );
    cy += ROW_STEP;
    if state.design.des == "auto" {
        let hint = auto_hint(state);
        c.ui.text(
            &hint,
            x + 4.0,
            paint::baseline(cy, 14.0, 10.5),
            10.5,
            p.TEXT_SOFT,
            false,
        );
        cy += 16.0;
    }
    nullable_color_row(c, x, cy, w, "Texto", "ink", state, p);
    cy += ROW_STEP;
    nullable_color_row(c, x, cy, w, "Etiquetas", "ink2", state, p);
    cy += ROW_STEP + 4.0;

    cy += section_header(c, x, cy, w, "Avatar", p);
    indexed_row(
        c, x, cy, w, "Marco", player_cards::FRAMES, state.design.af, "af", p,
    );
    cy += ROW_STEP;
    range_row(
        c,
        x,
        cy,
        w,
        "Tamaño",
        state.design.asz as f64,
        60.0,
        115.0,
        "asz",
        p,
    );
    cy += ROW_STEP;
    nullable_color_row(c, x, cy, w, "Fondo", "ab", state, p);
    cy += ROW_STEP;
    nullable_color_row(c, x, cy, w, "Aro", "ar", state, p);
    cy += ROW_STEP + 4.0;

    cy += section_header(c, x, cy, w, "Texto y estadísticas", p);
    indexed_row(
        c, x, cy, w, "Tipografía", player_cards::FONT_NAMES, state.design.fnt, "fnt", p,
    );
    cy += ROW_STEP;
    indexed_row(
        c, x, cy, w, "Nombre", player_cards::NAME_CASES, state.design.ns, "ns", p,
    );
    cy += ROW_STEP;
    indexed_row(
        c, x, cy, w, "Sombra texto", player_cards::TSHADOWS, state.design.ts, "ts", p,
    );
    cy += ROW_STEP;
    indexed_row(
        c, x, cy, w, "Estadísticas", player_cards::STAT_LAYOUTS, state.design.sl, "sl", p,
    );
    cy += ROW_STEP;
    indexed_row(
        c, x, cy, w, "Emblema", player_cards::EMBLEMS, state.design.em, "em", p,
    );
    cy += ROW_STEP;
    indexed_row(
        c, x, cy, w, "Bandera", player_cards::FLAG_STYLES, state.design.fs, "fs", p,
    );
}

#[allow(clippy::too_many_arguments)]
fn range_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: f64,
    min: f64,
    max: f64,
    field: &str,
    p: &Palette,
) {
    c.ui.fill_round(x, y, w, ROW, 8.0, p.accent(0.08));
    c.ui.stroke_round(x, y, w, ROW, 8.0, 1.0, p.accent(0.22));
    c.ui.text(
        label,
        x + 7.0,
        paint::baseline(y, ROW, 11.5),
        11.5,
        p.TEXT_SOFT,
        false,
    );

    let bar_x = x + 72.0;
    let bar_w = (w - 110.0).max(24.0);
    let bar_y = y + 8.0;
    let bar_h = 6.0;
    let fraction = if max > min {
        ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    c.ui.fill_round(bar_x, bar_y, bar_w, bar_h, 3.0, p.accent(0.28));
    c.ui.fill_round(bar_x, bar_y, bar_w * fraction, bar_h, 3.0, p.ACCENT);
    c.ui.fill_round(
        bar_x + bar_w * fraction - 4.0,
        bar_y - 3.0,
        8.0,
        12.0,
        4.0,
        p.TEXT_MID,
    );
    let shown = format!("{}", value.round() as i64);
    c.ui.text_centered(
        &shown,
        x + w - 16.0,
        paint::baseline(y, ROW, 10.5),
        10.5,
        p.TEXT_MID,
        false,
    );

    let arrow = 12.0;
    let hit_y = y + 3.0;
    let hit_h = ROW - 6.0;
    c.hit(
        bar_x,
        hit_y,
        arrow,
        hit_h,
        Action::PlayerCard(CardUiAction::SetNumber(field.to_string(), value - 1.0)),
    );
    c.hit(
        bar_x + bar_w - arrow,
        hit_y,
        arrow,
        hit_h,
        Action::PlayerCard(CardUiAction::SetNumber(field.to_string(), value + 1.0)),
    );
    let bar_inner = (bar_w - arrow * 2.0).max(1.0);
    let clicked = ((c.mouse.0 - bar_x - arrow) / bar_inner).clamp(0.0, 1.0) as f64;
    c.hit(
        bar_x + arrow,
        bar_y - 4.0,
        bar_inner,
        14.0,
        Action::PlayerCard(CardUiAction::SetNumber(
            field.to_string(),
            min + clicked * (max - min),
        )),
    );
}

fn nullable_color_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    field: &str,
    state: &CardViewState<'_>,
    p: &Palette,
) {
    let value = effective_color(state, field);
    c.ui.fill_round(x, y, w, ROW, 8.0, p.accent(0.08));
    c.ui.stroke_round(x, y, w, ROW, 8.0, 1.0, p.accent(0.22));
    c.ui.text(
        label,
        x + 7.0,
        paint::baseline(y, ROW, 11.5),
        11.5,
        p.TEXT_SOFT,
        false,
    );

    let swatch_x = x + 72.0;
    let swatch_w = 30.0;
    let swatch_y = y + 3.0;
    let swatch_h = ROW - 6.0;
    c.ui.fill_round(swatch_x, swatch_y, swatch_w, swatch_h, 5.0, hex_color(&value));
    c.ui.stroke_round(swatch_x, swatch_y, swatch_w, swatch_h, 5.0, 1.0, p.accent(0.45));
    c.hit(
        swatch_x,
        swatch_y,
        swatch_w,
        swatch_h,
        Action::PlayerCard(CardUiAction::SetOptionalColor(
            field.to_string(),
            Some(value.clone()),
        )),
    );

    let auto_w = 34.0;
    let auto_x = x + w - auto_w - 6.0;
    let palette_x = swatch_x + swatch_w + 6.0;
    let cell = 13.0;
    let gap = 3.0;
    for (index, hex) in SWATCHES.iter().enumerate() {
        let sx = palette_x + index as f32 * (cell + gap);
        if sx + cell > auto_x - 6.0 {
            break;
        }
        c.ui.fill_round(sx, swatch_y + 1.0, cell, cell, 3.0, hex_color(hex));
        c.ui.stroke_round(sx, swatch_y + 1.0, cell, cell, 3.0, 1.0, p.accent(0.35));
        c.hit(
            sx,
            swatch_y + 1.0,
            cell,
            cell,
            Action::PlayerCard(CardUiAction::SetOptionalColor(
                field.to_string(),
                Some((*hex).to_string()),
            )),
        );
    }

    let hover = c.hovered(auto_x, swatch_y, auto_w, swatch_h);
    c.ui.fill_round(
        auto_x,
        swatch_y,
        auto_w,
        swatch_h,
        5.0,
        if hover {
            p.accent(0.18)
        } else {
            p.accent(0.08)
        },
    );
    c.ui.stroke_round(
        auto_x,
        swatch_y,
        auto_w,
        swatch_h,
        5.0,
        1.0,
        p.accent(0.32),
    );
    c.ui.text_centered(
        "Auto",
        auto_x + auto_w / 2.0,
        paint::baseline(swatch_y, swatch_h, 10.0),
        10.0,
        p.TEXT_SOFT,
        false,
    );
    if hover {
        c.tooltip(
            "Volver al color automático del diseño",
            auto_x + auto_w / 2.0,
            swatch_y,
        );
    }
    c.hit(
        auto_x,
        swatch_y,
        auto_w,
        swatch_h,
        Action::PlayerCard(CardUiAction::SetOptionalColor(field.to_string(), None)),
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
}

#[allow(clippy::too_many_arguments)]
fn draw_button(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    kind: ButtonKind,
    action: CardUiAction,
    p: &Palette,
) {
    let hover = c.hovered(x, y, w, h);
    let (top, bottom, fg) = match kind {
        ButtonKind::Primary => (
            if hover { p.GREEN_HOVER } else { p.GREEN_A },
            p.GREEN_B,
            p.TEXT_HEAD,
        ),
        ButtonKind::Secondary => (
            if hover { p.BTN_HOVER_A } else { p.BTN_A },
            p.BTN_B,
            p.TEXT_HEAD,
        ),
    };
    c.ui.fill_vgrad_round(x, y, w, h, 8.0, top, bottom);
    c.ui.stroke_round(
        x,
        y,
        w,
        h,
        8.0,
        1.0,
        p.accent(if hover { 0.55 } else { 0.32 }),
    );
    c.ui.text(
        label,
        x + (w - c.ui.width(label, 12.5, true)) / 2.0,
        paint::baseline(y, h, 12.5),
        12.5,
        fg,
        true,
    );
    c.hit(x, y, w, h, Action::PlayerCard(action));
}

fn field_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: &str,
    focused: bool,
    action: CardUiAction,
    p: &Palette,
) {
    let h = ROW;
    c.ui.fill_round(x, y, w, h, 8.0, p.accent(0.08));
    c.ui.stroke_round(x, y, w, h, 8.0, 1.0, p.accent(0.22));
    c.ui.text(
        label,
        x + 7.0,
        paint::baseline(y, h, 11.5),
        11.5,
        p.TEXT_SOFT,
        false,
    );

    let input_x = x + 72.0;
    let input_w = (x + w - 8.0 - input_x).max(20.0);
    let input_y = y + 3.0;
    let input_h = h - 6.0;
    c.ui.fill_round(input_x, input_y, input_w, input_h, 6.0, p.INPUT);
    c.ui.stroke_round(
        input_x,
        input_y,
        input_w,
        input_h,
        6.0,
        1.0,
        if focused { p.ACCENT } else { p.accent(0.32) },
    );
    let text_x = input_x + 8.0;
    let shown = c.ui.truncate(value, input_w - 16.0, 11.5, false);
    c.ui.text(
        &shown,
        text_x,
        paint::baseline(input_y, input_h, 11.5),
        11.5,
        p.TEXT,
        false,
    );
    if focused && ((c.now * 2.0) as i32) % 2 == 0 {
        let caret = text_x + c.ui.width(&shown, 11.5, false) + 1.0;
        c.ui.fill_rect(caret, input_y + 2.0, 1.0, input_h - 4.0, p.TEXT);
    }
    c.hit(
        input_x,
        input_y,
        input_w,
        input_h,
        Action::PlayerCard(action),
    );
}

#[allow(clippy::too_many_arguments)]
fn select_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    value: &str,
    focused: bool,
    prev_action: CardUiAction,
    next_action: CardUiAction,
    p: &Palette,
) {
    let h = ROW;
    c.ui.fill_round(x, y, w, h, 8.0, p.accent(0.08));
    c.ui.stroke_round(x, y, w, h, 8.0, 1.0, p.accent(0.22));
    c.ui.text(
        label,
        x + 7.0,
        paint::baseline(y, h, 11.5),
        11.5,
        p.TEXT_SOFT,
        false,
    );

    let select_x = x + 72.0;
    let select_w = (x + w - 8.0 - select_x).max(40.0);
    let select_y = y + 3.0;
    let select_h = h - 6.0;
    c.ui.fill_round(select_x, select_y, select_w, select_h, 6.0, p.INPUT);
    c.ui.stroke_round(
        select_x,
        select_y,
        select_w,
        select_h,
        6.0,
        1.0,
        if focused { p.ACCENT } else { p.accent(0.32) },
    );
    let arrow = 18.0;
    let shown =
        c.ui.truncate(value, select_w - arrow * 2.0 - 8.0, 11.5, false);
    c.ui.text_centered(
        &shown,
        select_x + select_w / 2.0,
        paint::baseline(select_y, select_h, 11.5),
        11.5,
        p.TEXT_MID,
        false,
    );
    let mid_y = select_y + select_h / 2.0;
    c.ui.fill_triangle(
        (select_x + 11.0, mid_y - 3.0),
        (select_x + 11.0, mid_y + 3.0),
        (select_x + 6.0, mid_y),
        p.ACCENT,
    );
    c.ui.fill_triangle(
        (select_x + select_w - 11.0, mid_y - 3.0),
        (select_x + select_w - 11.0, mid_y + 3.0),
        (select_x + select_w - 6.0, mid_y),
        p.ACCENT,
    );
    c.hit(
        select_x,
        select_y,
        arrow,
        select_h,
        Action::PlayerCard(prev_action),
    );
    c.hit(
        select_x + select_w - arrow,
        select_y,
        arrow,
        select_h,
        Action::PlayerCard(next_action.clone()),
    );
    c.hit(
        select_x + arrow,
        select_y,
        (select_w - arrow * 2.0).max(1.0),
        select_h,
        Action::PlayerCard(next_action),
    );
}

pub fn export_card_png(ui: &Ui, state: &CardViewState<'_>) -> Result<std::path::PathBuf, String> {
    let default_name = format!("carta-{}.png", sanitized_name(state.name));
    let mut path = crate::platform::save_file("Descargar PNG", &default_name)
        .ok_or_else(|| "No se eligió un destino".to_string())?;
    if path.extension().and_then(|ext| ext.to_str()) != Some("png") {
        path.set_extension("png");
    }

    let scale = 2.0_f32;
    let width = (CARD_W * scale).round() as u32;
    let height = (CARD_H * scale).round() as u32;
    let target = render_target(width, height);
    target.texture.set_filter(FilterMode::Linear);
    set_camera(&Camera2D {
        zoom: vec2(2.0 / width as f32, -2.0 / height as f32),
        target: vec2(width as f32 / 2.0, height as f32 / 2.0),
        render_target: Some(target.clone()),
        ..Default::default()
    });
    paint::set_layout_size(width, height);
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    let mut hits = Vec::new();
    let mut canvas = Canvas {
        ui,
        hits: &mut hits,
        mouse: (-10000.0, -10000.0),
        now: 0.0,
    };
    let mut export_state = state.clone();
    export_state.export = true;
    draw_card(&mut canvas, 0.0, 0.0, width as f32, height as f32, &export_state);
    unsafe {
        macroquad::window::get_internal_gl().flush();
    }
    let image = target.texture.get_texture_data();
    paint::clear_layout_size();
    set_default_camera();

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("No se pudo crear el destino: {error}"))?;
        }
    }

    std::fs::File::create(&path)
        .map_err(|error| format!("No se pudo escribir el PNG: {error}"))?;
    let path_text = path.to_string_lossy().to_string();
    image.export_png(&path_text);
    Ok(path)
}

pub fn draw(c: &mut Canvas, state: &CardViewState<'_>) {
    if !state.visible || !state.editor {
        return;
    }
    draw_editor(c, state);
}
