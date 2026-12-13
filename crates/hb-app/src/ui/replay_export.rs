use macroquad::prelude::{Color, Rect};

use super::paint;
use super::screens::Canvas;
use super::theme;
use super::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayExportFocus {
    Format,
    Resolution,
    Fps,
    Range,
    From,
    To,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReplayExportAction {
    Cancel,
    EditFrom,
    EditTo,
    Start,
    Format(usize),
    Resolution(usize),
    Fps(usize),
    Range(usize),
    From(f64),
    To(f64),
    Progress(f32),
}

#[derive(Clone, Debug)]
pub struct ReplayExportState {
    pub visible: bool,
    pub format: usize,
    pub resolution: usize,
    pub fps: usize,
    pub range: usize,
    pub from: f64,
    pub to: f64,

    pub progress: f32,
    pub busy: bool,
    pub focus: ReplayExportFocus,
    draft: Option<String>,
    replace_on_type: bool,
}

impl Default for ReplayExportState {
    fn default() -> Self {
        Self {
            visible: false,
            format: 0,
            resolution: 0,
            fps: 2,
            range: 0,
            from: 0.0,
            to: 0.0,
            progress: -1.0,
            busy: false,
            focus: ReplayExportFocus::Format,
            draft: None,
            replace_on_type: false,
        }
    }
}

pub const CHAT_HEIGHT: f32 = 180.;
const RES_KEY: [&str; 3] = ["720", "480", "360"];
const RANGE_KEY: [&str; 3] = ["todo", "rango", "goles"];
impl ReplayExportState {
    pub(super) fn load_options(&mut self) {
        use crate::content::local_storage::get;
        let index = |key, vals: &[&str], default| {
            get(key)
                .and_then(|s| vals.iter().position(|v| *v == s))
                .unwrap_or(default)
        };
        self.resolution = index("pandaReplayExRes", &RES_KEY, 0);
        self.fps = index("pandaReplayExFps", &FPS, 2);
        self.range = index("pandaReplayExRange", &RANGE_KEY, 0);
        let time = |key| {
            get(key)
                .and_then(|s| parse_time(&s))
                .filter(|v| v.is_finite() && *v >= 0.)
                .unwrap_or(0.)
        };
        self.from = time("pandaReplayExFrom");
        self.to = time("pandaReplayExTo");
    }
    pub(super) fn begin_time(&mut self, from: bool) {
        let (focus, value) = if from {
            (ReplayExportFocus::From, self.from)
        } else {
            (ReplayExportFocus::To, self.to)
        };
        self.focus = focus;
        self.replace_on_type = true;
        self.draft = Some(if !from && value <= 0. {
            String::new()
        } else {
            time_str(value)
        });
    }
    pub(super) fn type_char(&mut self, ch: char) {
        if let Some(s) = self.draft.as_mut() {
            if std::mem::take(&mut self.replace_on_type) {
                s.clear();
            }
            if s.len() + ch.len_utf8() <= 32 {
                s.push(ch);
            }
        }
    }
    pub(super) fn backspace(&mut self) {
        if let Some(s) = self.draft.as_mut() {
            if std::mem::take(&mut self.replace_on_type) {
                s.clear();
            } else {
                s.pop();
            }
        }
    }
    pub(super) fn commit_time(&mut self) {
        if let Some(text) = self.draft.take() {
            let seconds = parse_time(&text).unwrap_or(0.);
            if self.focus == ReplayExportFocus::From {
                self.from = seconds;
            } else {
                self.to = seconds;
            }
            self.save_options();
        }
    }

    pub(crate) fn displayed_time(&self, from: bool) -> String {
        let focus = if from { ReplayExportFocus::From } else { ReplayExportFocus::To };
        if self.focus == focus {
            if let Some(draft) = &self.draft {
                return draft.clone();
            }
        }
        let value = if from { self.from } else { self.to };
        if !from && value <= 0.0 {
            String::new()
        } else {
            time_str(value)
        }
    }

    pub(super) fn save_options(&self) {
        crate::content::local_storage::edit(|e| {
            e.set("pandaReplayExRes", RES_KEY[self.resolution]);
            e.set("pandaReplayExRange", RANGE_KEY[self.range]);
            e.set("pandaReplayExFps", FPS[self.fps]);
            e.set("pandaReplayExFrom", self.from.to_string());
            e.set(
                "pandaReplayExTo",
                if self.to > 0. {
                    self.to.to_string()
                } else {
                    String::new()
                },
            );
        });
    }
}

pub const FORMATS: [&str; 5] = ["WebM", "MP4", "MKV", "MOV", "AVI"];

pub const RESOLUTIONS: [&str; 3] = ["720p", "480p", "360p"];

pub const FPS: [&str; 5] = ["60", "45", "30", "24", "15"];

pub const RANGES: [&str; 3] = ["Todo", "Rango", "Goles"];

const PANEL_W: f32 = 420.0;
const PANEL_H: f32 = 360.0;
const PANEL_RADIUS: f32 = 14.0;
const TITLE_H: f32 = 30.0;
const ROW_H: f32 = 25.0;
const ROW_STEP: f32 = 27.0;
const PAD: f32 = 13.0;
const LABEL_SIZE: f32 = 12.5;
const VALUE_SIZE: f32 = 12.0;
const SELECT_W: f32 = 180.0;
const SEG_W: f32 = 236.0;
const STEPPER_W: f32 = 24.0;
const TIME_W: f32 = 76.0;
const BUTTON_H: f32 = 30.0;
const TIME_STEP: f64 = 5.0;

fn hit(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, action: ReplayExportAction) {
    c.hit(x, y, w, h, Action::ReplayExportUi(action.clone()));
}

fn border(focused: bool) -> Color {
    if focused {
        theme::get().ACCENT
    } else {
        theme::get().accent(0.22)
    }
}

fn parse_time(text: &str) -> Option<f64> {
    fn component(s: &str) -> Option<f64> {
        let s = s.trim_start().replacen(',', ".", 1);
        let bytes = s.as_bytes();
        let mut n = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
        let start = n;
        while bytes.get(n).is_some_and(u8::is_ascii_digit) {
            n += 1;
        }
        if bytes.get(n) == Some(&b'.') {
            n += 1;
            while bytes.get(n).is_some_and(u8::is_ascii_digit) {
                n += 1;
            }
        }
        if n == start {
            return None;
        }
        if matches!(bytes.get(n), Some(b'e' | b'E')) {
            let mut end = n + 1 + usize::from(matches!(bytes.get(n + 1), Some(b'+' | b'-')));
            let digits = end;
            while bytes.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if end > digits {
                n = end;
            }
        }
        s[..n]
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.)
    }
    let mut seconds = 0.;
    for (i, s) in text.trim().split(':').enumerate() {
        if i >= 3 {
            return None;
        }
        seconds = seconds * 60. + component(s)?;
    }
    seconds.is_finite().then_some(seconds)
}
fn time_str(seconds: f64) -> String {
    let total = if seconds.is_finite() {
        seconds.round() as u64
    } else {
        0
    };
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60)
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

fn row(c: &Canvas, x: f32, y: f32, w: f32) {
    c.ui.fill_rect(x, y, w, ROW_H, theme::get().accent(0.05));
    c.ui.fill_rect(x, y + ROW_H - 1.0, w, 1.0, theme::get().accent(0.07));
}

#[allow(clippy::too_many_arguments)]
fn select_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    options: &[&str],
    selected: usize,
    focused: bool,
    actions: Vec<Action>,
) {
    row(c, x, y, w);
    let baseline = paint::baseline(y, ROW_H, LABEL_SIZE);
    c.ui.text(
        label,
        x + PAD,
        baseline,
        LABEL_SIZE,
        theme::get().TEXT_SOFT,
        false,
    );
    let sx = x + w - PAD - SELECT_W;
    let sy = y + 4.0;
    let sh = ROW_H - 8.0;
    c.ui.fill_round(sx, sy, SELECT_W, sh, 7.0, theme::get().INPUT);
    c.ui.stroke_round(sx, sy, SELECT_W, sh, 7.0, 1.0, border(focused));
    c.ui.text(
        options.get(selected).copied().unwrap_or(""),
        sx + 7.0,
        paint::baseline(sy, sh, VALUE_SIZE),
        VALUE_SIZE,
        theme::get().TEXT,
        false,
    );
    let caret_x = sx + SELECT_W - 14.0;
    let caret_y = sy + sh / 2.0;
    c.ui.fill_triangle(
        (caret_x, caret_y - 2.0),
        (caret_x + 8.0, caret_y - 2.0),
        (caret_x + 4.0, caret_y + 3.0),
        theme::get().ACCENT,
    );
    c.hit(
        sx,
        sy,
        SELECT_W,
        sh,
        Action::OpenSelect {
            options: options.iter().map(|value| (*value).to_string()).collect(),
            actions,
            selected,
        },
    );
}

fn segment_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    options: &[&str],
    selected: usize,
    focused: bool,
) {
    row(c, x, y, w);
    c.ui.text(
        label,
        x + PAD,
        paint::baseline(y, ROW_H, LABEL_SIZE),
        LABEL_SIZE,
        theme::get().TEXT_SOFT,
        false,
    );
    let sx = x + w - PAD - SEG_W;
    let sy = y + 3.0;
    let sh = ROW_H - 6.0;
    c.ui.fill_round(sx, sy, SEG_W, sh, 9.0, theme::get().accent(0.28));
    c.ui.stroke_round(sx, sy, SEG_W, sh, 9.0, 1.0, border(focused));
    let gap = 2.0;
    let count = options.len().max(1) as f32;
    let bw = (SEG_W - 4.0 - gap * (count - 1.0)) / count;
    for (index, option) in options.iter().enumerate() {
        let bx = sx + 2.0 + index as f32 * (bw + gap);
        let active = index == selected;
        let hover = c.hovered(bx, sy, bw, sh);
        if active {
            c.ui.fill_vgrad_round(
                bx,
                sy,
                bw,
                sh,
                7.0,
                theme::get().accent(0.42),
                theme::get().accent(0.22),
            );
            c.ui.stroke_round(bx, sy, bw, sh, 7.0, 1.0, theme::get().accent(0.55));
        } else if hover {
            c.ui.fill_round(bx, sy, bw, sh, 7.0, theme::get().accent(0.16));
        }
        let tw = c.ui.width_semibold(option, 11.5);
        c.ui.text_semibold(
            option,
            bx + (bw - tw) / 2.0,
            paint::baseline(sy, sh, 11.5),
            11.5,
            if active {
                theme::get().TEXT_HEAD
            } else {
                theme::get().TEXT_MID
            },
        );
        hit(c, bx, sy, bw, sh, ReplayExportAction::Range(index));
    }
}

fn stepper(c: &mut Canvas, x: f32, y: f32, h: f32, label: &str, action: ReplayExportAction) {
    let hover = c.hovered(x, y, STEPPER_W, h);
    c.ui.fill_round(
        x,
        y,
        STEPPER_W,
        h,
        6.0,
        theme::get().accent(if hover { 0.20 } else { 0.10 }),
    );
    c.ui.stroke_round(x, y, STEPPER_W, h, 6.0, 1.0, border(hover));
    c.ui.text_centered(
        label,
        x + STEPPER_W / 2.0,
        paint::baseline(y, h, 13.0),
        13.0,
        theme::get().TEXT_HEAD,
        true,
    );
    hit(c, x, y, STEPPER_W, h, action);
}

#[allow(clippy::too_many_arguments)]
fn time_row(
    c: &mut Canvas,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    seconds: f64,
    draft: Option<&str>,
    is_from: bool,
    duration: f64,
) {
    row(c, x, y, w);
    c.ui.text(
        label,
        x + PAD,
        paint::baseline(y, ROW_H, LABEL_SIZE),
        LABEL_SIZE,
        theme::get().TEXT_SOFT,
        false,
    );
    let plus_x = x + w - PAD - STEPPER_W;
    let minus_x = plus_x - STEPPER_W - 4.0;
    let field_x = minus_x - TIME_W - 4.0;
    let field_y = y + 4.0;
    let field_h = ROW_H - 8.0;
    let focused = draft.is_some();
    let shown = if let Some(text) = draft {
        text.to_owned()
    } else if is_from || seconds > 0.0 {
        time_str(seconds)
    } else {
        if duration > 0. {
            time_str(duration)
        } else {
            "Fin".to_string()
        }
    };
    c.ui.fill_round(field_x, field_y, TIME_W, field_h, 7.0, theme::get().INPUT);
    c.ui.stroke_round(field_x, field_y, TIME_W, field_h, 7.0, 1.0, border(focused));
    c.ui.text_centered(
        &shown,
        field_x + TIME_W / 2.0,
        paint::baseline(field_y, field_h, VALUE_SIZE),
        VALUE_SIZE,
        if is_from || seconds > 0.0 {
            theme::get().TEXT
        } else {
            theme::get().TEXT_DIM
        },
        false,
    );
    if focused {
        let blink = ((c.now * 2.0) as i32) % 2 == 0;
        if blink {
            let caret = field_x + TIME_W / 2.0 + c.ui.width(&shown, VALUE_SIZE, false) / 2.0 + 1.0;
            c.ui.fill_rect(caret, field_y + 2.0, 1.0, field_h - 4.0, theme::get().TEXT);
        }
    }
    let make = |value: f64| {
        if is_from {
            ReplayExportAction::From(value)
        } else {
            ReplayExportAction::To(value)
        }
    };
    let dec = (seconds - TIME_STEP).max(0.0);
    let inc = seconds.max(0.0) + TIME_STEP;
    stepper(c, minus_x, field_y, field_h, "−", make(dec));
    stepper(c, plus_x, field_y, field_h, "+", make(inc));
    hit(
        c,
        field_x,
        field_y,
        TIME_W,
        field_h,
        if is_from {
            ReplayExportAction::EditFrom
        } else {
            ReplayExportAction::EditTo
        },
    );
}

fn progress(c: &mut Canvas, x: f32, y: f32, w: f32, fraction: f32) {
    let h = 6.0;
    c.ui.fill_round(x, y, w, h, 3.0, theme::get().accent(0.15));
    c.ui.stroke_round(x, y, w, h, 3.0, 1.0, theme::get().accent(0.10));
    let filled = (fraction.clamp(0.0, 1.0) * w).max(0.0);
    if filled > 0.0 {
        c.ui.clip(Rect::new(x, y, w, h));
        c.ui.fill_hgrad(
            x,
            y,
            filled,
            h,
            theme::get().BTN_A,
            theme::get().BTN_HOVER_A,
        );
        c.ui.unclip();
    }
    let clicked = ((c.mouse.0 - x) / w).clamp(0.0, 1.0);
    hit(
        c,
        x,
        y - 3.0,
        w,
        h + 6.0,
        ReplayExportAction::Progress(clicked),
    );
}

fn cancel_button(c: &mut Canvas, x: f32, y: f32, w: f32) {
    let hover = c.hovered(x, y, w, BUTTON_H);
    c.ui.fill_round(
        x,
        y,
        w,
        BUTTON_H,
        8.0,
        Color::new(0.84, 0.29, 0.29, if hover { 0.34 } else { 0.22 }),
    );
    c.ui.stroke_round(
        x,
        y,
        w,
        BUTTON_H,
        8.0,
        1.0,
        Color::new(0.84, 0.29, 0.29, 0.45),
    );
    c.ui.text_centered(
        "Cancelar",
        x + w / 2.0,
        paint::baseline(y, BUTTON_H, 13.5),
        13.5,
        theme::get().TEXT_HEAD,
        true,
    );
    hit(c, x, y, w, BUTTON_H, ReplayExportAction::Cancel);
}

fn start_button(c: &mut Canvas, x: f32, y: f32, w: f32, busy: bool) {
    if busy {
        c.ui.fill_round(x, y, w, BUTTON_H, 8.0, theme::get().DISABLED);
        c.ui.text_centered(
            "Descargar",
            x + w / 2.0,
            paint::baseline(y, BUTTON_H, 13.5),
            13.5,
            Color::new(0.62, 0.62, 0.62, 1.0),
            true,
        );
        return;
    }
    let hover = c.hovered(x, y, w, BUTTON_H);
    c.ui.fill_vgrad_round(
        x,
        y,
        w,
        BUTTON_H,
        8.0,
        theme::get().accent(if hover { 0.46 } else { 0.30 }),
        theme::get().accent(if hover { 0.30 } else { 0.20 }),
    );
    c.ui.stroke_round(x, y, w, BUTTON_H, 8.0, 1.0, theme::get().accent(0.55));
    c.ui.text_centered(
        "Descargar",
        x + w / 2.0,
        paint::baseline(y, BUTTON_H, 13.5),
        13.5,
        theme::get().TEXT_HEAD,
        true,
    );
    hit(c, x, y, w, BUTTON_H, ReplayExportAction::Start);
}

pub fn draw(c: &mut Canvas, state: &ReplayExportState, duration: f64, goals: usize) {
    if !state.visible {
        return;
    }
    let x = (c.width() - PANEL_W) / 2.0;
    let y = (c.height() - PANEL_H) / 2.0 + super::anim::enter("replay-export", 10.);
    if state.busy {
        c.hit_blocker(0., 0., c.width(), c.height());
    } else {
        hit(c, 0., 0., c.width(), c.height(), ReplayExportAction::Cancel);
    }
    c.hit_blocker(x, y, PANEL_W, PANEL_H);

    for (offset, alpha) in [(8.0_f32, 0.05_f32), (4.0, 0.07), (2.0, 0.10)] {
        c.ui.fill_round(
            x - offset,
            y + offset,
            PANEL_W + offset * 2.0,
            PANEL_H + offset * 2.0,
            PANEL_RADIUS + offset,
            Color::new(0.0, 0.0, 0.0, alpha),
        );
    }
    c.ui.fill_vgrad_round(
        x,
        y,
        PANEL_W,
        PANEL_H,
        PANEL_RADIUS,
        theme::get().PANEL3_A,
        theme::get().PANEL3_B,
    );
    c.ui.stroke_round(
        x,
        y,
        PANEL_W,
        PANEL_H,
        PANEL_RADIUS,
        1.0,
        theme::get().accent(0.28),
    );

    c.ui.fill_round4(
        x,
        y,
        PANEL_W,
        TITLE_H,
        [PANEL_RADIUS, PANEL_RADIUS, 0.0, 0.0],
        theme::get().accent(0.06),
    );
    c.ui.fill_rect(
        x,
        y + TITLE_H - 1.0,
        PANEL_W,
        1.0,
        theme::get().accent(0.18),
    );

    let title_color = {
        let palette = theme::get();
        palette.with_alpha(palette.TEXT_HEAD, 0.65)
    };
    c.ui.text_semibold(
        "Exportar replay",
        x + PAD,
        paint::baseline(y, TITLE_H, 11.0),
        11.0,
        title_color,
    );

    let mut ry = y + TITLE_H + 8.0;
    select_row(
        c,
        x,
        ry,
        PANEL_W,
        "Formato",
        &FORMATS,
        state.format,
        state.focus == ReplayExportFocus::Format,
        (0..FORMATS.len())
            .map(|index| Action::ReplayExportUi(ReplayExportAction::Format(index)))
            .collect(),
    );
    ry += ROW_STEP;
    select_row(
        c,
        x,
        ry,
        PANEL_W,
        "Resolución",
        &RESOLUTIONS,
        state.resolution,
        state.focus == ReplayExportFocus::Resolution,
        (0..RESOLUTIONS.len())
            .map(|index| Action::ReplayExportUi(ReplayExportAction::Resolution(index)))
            .collect(),
    );
    ry += ROW_STEP;
    select_row(
        c,
        x,
        ry,
        PANEL_W,
        "FPS",
        &FPS,
        state.fps,
        state.focus == ReplayExportFocus::Fps,
        (0..FPS.len())
            .map(|index| Action::ReplayExportUi(ReplayExportAction::Fps(index)))
            .collect(),
    );
    ry += ROW_STEP;
    segment_row(
        c,
        x,
        ry,
        PANEL_W,
        "Rango",
        &RANGES,
        state.range,
        state.focus == ReplayExportFocus::Range,
    );
    ry += ROW_STEP;
    if state.range == 1 {
        time_row(
            c,
            x,
            ry,
            PANEL_W,
            "Desde",
            state.from,
            state
                .draft
                .as_deref()
                .filter(|_| state.focus == ReplayExportFocus::From),
            true,
            duration,
        );
        ry += ROW_STEP;
        time_row(
            c,
            x,
            ry,
            PANEL_W,
            "Hasta",
            state.to,
            state
                .draft
                .as_deref()
                .filter(|_| state.focus == ReplayExportFocus::To),
            false,
            duration,
        );
        ry += ROW_STEP;
    }
    let mut info_y = ry + 6.0;
    let info = match state.range {
        1 if duration > 0. => Some(format!("de {}", time_str(duration))),
        2 => Some(format!(
            "{goals} {} (±3s)",
            if goals == 1 { "gol" } else { "goles" }
        )),
        _ => None,
    };
    if let Some(info) = info {
        c.ui.text(
            &info,
            x + PAD,
            paint::baseline(info_y, 14., 11.5),
            11.5,
            theme::get().TEXT_SOFT,
            false,
        );
        info_y += 17.;
    }
    if state.busy {
        progress(c, x + PAD, info_y, PANEL_W - PAD * 2.0, state.progress);
        info_y += 14.0;
    }
    let status = if state.busy {
        format!(
            "Exportando… {}%",
            (state.progress.clamp(0.0, 1.0) * 100.0).round() as i32
        )
    } else if state.progress >= 0.0 {
        "Vídeo guardado en la carpeta de exportaciones.".to_string()
    } else {
        "Elige formato, resolución y rango.".to_string()
    };
    c.ui.text(
        &status,
        x + PAD,
        paint::baseline(info_y, 14.0, 11.5),
        11.5,
        theme::get().TEXT_SOFT,
        false,
    );

    let buttons_x = x + PAD;
    let buttons_w = PANEL_W - PAD * 2.0;
    let half = (buttons_w - 8.0) / 2.0;
    let buttons_y = y + PANEL_H - BUTTON_H - 12.0;
    cancel_button(c, buttons_x, buttons_y, half);
    start_button(c, buttons_x + half + 8.0, buttons_y, half, state.busy);
}

