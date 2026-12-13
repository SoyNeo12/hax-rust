use super::{anim, paint, screens::Canvas, theme, Action, Focus, WheelArea};
use crate::content::plugins::{
    registry::PluginRegistry,
    runtime::PluginsRuntime,
    scripts::HighlightCategory,
    types::{PluginValue, PluginVariable},
};
use macroquad::prelude::{Color, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Catalog,
    Detail,
    Scripts,
    Guide,
    Editor,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Catalog,
    Variables,
    Scripts,
    Guide,
    Code,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GuideKind {
    Lead,
    Heading,
    Signature,
    Description,
    Code,
    Tip,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GuideLine {
    pub kind: GuideKind,
    pub text: String,
}
impl GuideLine {
    pub(crate) fn new(kind: GuideKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PluginsUiAction {
    Close,
    CopyExample,
    Page(Page),
    Select(usize),
    Toggle(usize, bool),
    SetValue {
        plugin: usize,
        key: String,
        value: PluginValue,
    },
    EditValue(usize),
    CommitValue,
    NewScript,
    EditScript(usize),
    DeleteScript(usize),
    SaveScript,
    CancelEditor,
    FocusName,
    FocusCode,
    Scroll(Pane, isize, usize),
    ApplyCompletion(usize),
    ClickCode {
        line: usize,
        col: usize,
    },
}
impl PluginsUiAction {

    pub(crate) fn requires_host(&self) -> bool {
        !matches!(
            self,
            Self::Close
                | Self::CopyExample
                | Self::CancelEditor
                | Self::Select(_)
                | Self::Page(Page::Catalog | Page::Detail | Page::Scripts | Page::Guide)
                | Self::Scroll(
                    Pane::Catalog | Pane::Variables | Pane::Scripts | Pane::Guide,
                    ..
                )
        )
    }
}
use PluginsUiAction as A;
const CELL: f32 = 8.;
const LINE: f32 = 17.;
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.), h.max(0.))
}
fn over(c: &Canvas, r: Rect) -> bool {
    c.hovered(r.x, r.y, r.w, r.h)
}
fn hit(c: &mut Canvas, r: Rect, a: A) {
    c.hit(r.x, r.y, r.w, r.h, Action::Plugins(a));
}
fn fill(c: &Canvas, r: Rect, color: Color) {
    c.ui.fill_round(r.x, r.y, r.w, r.h, 6., color);
}
fn text(c: &Canvas, r: Rect, label: &str, size: f32, color: Color, bold: bool) {
    let shown = c.ui.truncate_ref(label, r.w, size, bold);
    c.ui.text(
        &shown,
        r.x,
        paint::baseline(r.y, r.h, size),
        size,
        color,
        bold,
    );
}
fn guide_text(
    c: &Canvas,
    lines: &mut Vec<GuideLine>,
    value: &str,
    width: f32,
    size: f32,
    kind: GuideKind,
) {
    lines.extend(
        super::screens::wrap_ui(c, value, width, size)
            .into_iter()
            .map(|line| GuideLine::new(kind, line)),
    );
}
fn guide_code(lines: &mut Vec<GuideLine>, source: &str, width: f32, kind: GuideKind) {
    let columns = (width / CELL).floor().max(1.0) as usize;
    for source_line in source.lines() {
        let chars: Vec<char> = source_line.chars().collect();
        if chars.is_empty() {
            lines.push(GuideLine::new(kind, String::new()));
        } else {
            for part in chars.chunks(columns) {
                lines.push(GuideLine::new(kind, part.iter().collect::<String>()));
            }
        }
    }
}
fn button(c: &mut Canvas, r: Rect, label: &str, a: A, active: bool) {
    let p = theme::get();
    fill(
        c,
        r,
        p.accent(if active {
            0.27
        } else if over(c, r) {
            0.18
        } else {
            0.08
        }),
    );
    c.ui.text_centered(
        label,
        r.x + r.w / 2.,
        paint::baseline(r.y, r.h, 13.),
        13.,
        if active { p.ACCENT_BRIGHT } else { p.TEXT_HEAD },
        true,
    );
    hit(c, r, a);
}
fn field(
    c: &mut Canvas,
    r: Rect,
    value: &str,
    placeholder: &str,
    focus: bool,
    selected: bool,
    a: A,
) {
    let p = theme::get();
    fill(
        c,
        r,
        if selected && focus {
            p.accent(0.28)
        } else {
            p.INPUT_SOFT
        },
    );
    c.ui.stroke_round(
        r.x,
        r.y,
        r.w,
        r.h,
        6.,
        1.,
        if focus { p.ACCENT } else { p.accent(0.22) },
    );
    text(
        c,
        rect(r.x + 8., r.y, r.w - 16., r.h),
        if value.is_empty() { placeholder } else { value },
        13.,
        if value.is_empty() { p.TEXT_DIM } else { p.TEXT },
        false,
    );
    if focus && !selected {
        let width = c.ui.width(value, 13., false).min((r.w - 17.).max(0.));
        c.ui.caret(r.x + 8. + width, r.y + (r.h - 16.) / 2., 16., p.ACCENT);
    }
    hit(c, r, a);
}
fn switch(c: &Canvas, x: f32, y: f32, on: bool, id: &str) {
    let p = theme::get();
    let t = anim::to(
        anim::key(id) ^ anim::key("plugin-switch"),
        on as u8 as f32,
        on as u8 as f32,
        22.,
    );
    c.ui.fill_round(
        x,
        y,
        32.,
        18.,
        9.,
        if on { p.ACCENT } else { p.accent(0.22) },
    );
    c.ui.fill_round(
        x + 3. + 14. * t,
        y + 3.,
        12.,
        12.,
        6.,
        if on { p.PANEL_A } else { p.TEXT_SOFT },
    );
}

fn rows(
    c: &mut Canvas,
    r: Rect,
    step: f32,
    len: usize,
    offset: usize,
    pane: Pane,
) -> std::ops::Range<usize> {
    let mut n = (r.h / step) as usize;
    if n == 0 {
        return 0..0;
    }
    let pager = len > n && r.h >= step + 24.;
    if pager {
        n = ((r.h - 24.) / step).max(1.) as usize;
    }
    let max = len.saturating_sub(n);
    let first = offset.min(max);
    if max > 0 {
        c.wheel_area(r, WheelArea::Plugins(pane), max);
        if !pager {
            return first..(first + n).min(len);
        }
        let py = r.y + r.h - 22.;
        let bx = r.x + r.w - 60.;
        if first > 0 {
            button(
                c,
                rect(bx, py, 28., 22.),
                "‹",
                A::Scroll(pane, -(n as isize), max),
                false,
            );
        }
        if first < max {
            button(
                c,
                rect(bx + 32., py, 28., 22.),
                "›",
                A::Scroll(pane, n as isize, max),
                false,
            );
        }
    }
    first..(first + n).min(len)
}
fn catalog(c: &mut Canvas, r: Rect, rt: &PluginsRuntime, reg: &PluginRegistry) {
    let range = rows(
        c,
        r,
        37.,
        reg.plugins.len(),
        rt.first[Pane::Catalog as usize],
        Pane::Catalog,
    );
    let p = theme::get();
    for (row, i) in range.enumerate() {
        let plugin = &reg.plugins[i];
        let y = r.y + row as f32 * 37.;
        let box_ = rect(r.x, y, r.w, 33.);
        let selected = i == rt.selected;
        if selected || over(c, box_) {
            fill(c, box_, p.accent(if selected { 0.16 } else { 0.08 }));
        }
        text(
            c,
            rect(
                r.x + 8.,
                y,
                r.w - if rt.can_manage() { 57. } else { 16. },
                33.,
            ),
            &plugin.name,
            14.,
            p.TEXT_HEAD,
            selected,
        );
        hit(c, box_, A::Select(i));
        if !rt.can_manage() {
            continue;
        }
        let on = reg
            .state
            .get(&plugin.id)
            .map_or(plugin.enabled, |s| s.enabled);
        switch(c, r.x + r.w - 39., y + 7., on, &plugin.id);
        hit(c, rect(r.x + r.w - 46., y, 46., 33.), A::Toggle(i, !on));
    }
}
fn detail(c: &mut Canvas, r: Rect, rt: &PluginsRuntime, reg: &PluginRegistry, focus: Focus) {
    let Some(p) = reg.plugins.get(rt.selected) else {
        return;
    };
    let tx = theme::get();
    let edit = reg
        .custom_scripts
        .iter()
        .position(|s| s.id == p.id)
        .filter(|_| rt.can_manage());
    text(
        c,
        rect(r.x, r.y, r.w - if edit.is_some() { 68. } else { 0. }, 24.),
        &p.name,
        17.,
        tx.TEXT_HEAD,
        true,
    );
    if let Some(i) = edit {
        button(
            c,
            rect(r.x + r.w - 62., r.y, 62., 24.),
            "Editar",
            A::EditScript(i),
            false,
        );
    }
    let body = rect(r.x, r.y + 30., r.w, r.h - 30.);
    let range = rows(
        c,
        body,
        52.,
        p.variables.len(),
        rt.first[Pane::Variables as usize],
        Pane::Variables,
    );
    for (row, i) in range.enumerate() {
        let v = &p.variables[i];
        let y = body.y + row as f32 * 52.;
        let label = match v {
            PluginVariable::Text { label, .. }
            | PluginVariable::Textarea { label, .. }
            | PluginVariable::Number { label, .. }
            | PluginVariable::Range { label, .. }
            | PluginVariable::Color { label, .. }
            | PluginVariable::Boolean { label, .. }
            | PluginVariable::Select { label, .. } => label,
        };
        let value = reg
            .state
            .get(&p.id)
            .and_then(|s| s.values.get(v.key()))
            .cloned()
            .unwrap_or_else(|| crate::content::plugins::registry::default_value(v));
        let set = |value| A::SetValue {
            plugin: rt.selected,
            key: v.key().into(),
            value,
        };
        text(c, rect(r.x, y, r.w, 18.), label, 12., tx.TEXT_SOFT, true);
        let box_ = rect(r.x, y + 19., r.w, 27.);
        if !rt.can_manage() {
            let display = match v {
                PluginVariable::Boolean { .. } => if value.as_bool() == Some(true) {
                    "Sí"
                } else {
                    "No"
                }
                .into(),
                PluginVariable::Select { options, .. } => options
                    .iter()
                    .find(|o| o.value == value)
                    .map(|o| o.label.clone())
                    .unwrap_or_default(),
                _ => value_text(&value),
            };
            text(c, box_, &display, 13., tx.TEXT_DIM, false);
            continue;
        }
        match v {
            PluginVariable::Boolean { .. } => {
                let on = value.as_bool().unwrap_or(false);
                switch(c, r.x + 2., box_.y + 4., on, v.key());
                hit(c, rect(r.x, box_.y, 46., 27.), set(PluginValue::Bool(!on)));
            }
            PluginVariable::Select { options, .. } if !options.is_empty() => {
                let idx = options.iter().position(|o| o.value == value).unwrap_or(0);
                fill(c, box_, tx.INPUT_SOFT);
                text(
                    c,
                    rect(r.x + 8., box_.y, r.w - 26., 27.),
                    &options[idx].label,
                    13.,
                    tx.TEXT,
                    false,
                );
                c.ui.text(
                    "▾",
                    r.x + r.w - 18.,
                    paint::baseline(box_.y, 27., 13.),
                    13.,
                    tx.TEXT_SOFT,
                    false,
                );
                c.hit(
                    r.x,
                    box_.y,
                    r.w,
                    27.,
                    Action::OpenSelect {
                        options: options.iter().map(|o| o.label.clone()).collect(),
                        selected: idx,
                        actions: options
                            .iter()
                            .map(|o| Action::Plugins(set(o.value.clone())))
                            .collect(),
                    },
                );
            }
            _ => {
                let draft = rt
                    .value_draft
                    .as_ref()
                    .filter(|(n, _)| *n == i && focus == Focus::PluginValue);
                let display = value_text(&value);
                let w = if draft.is_some() { r.w - 64. } else { r.w };
                field(
                    c,
                    rect(r.x, box_.y, w, 27.),
                    draft.map_or(display.as_str(), |(_, s)| s.as_str()),
                    "—",
                    draft.is_some(),
                    rt.select_field,
                    A::EditValue(i),
                );
                if draft.is_some() {
                    button(
                        c,
                        rect(r.x + w + 4., box_.y, 60., 27.),
                        "Aplicar",
                        A::CommitValue,
                        true,
                    );
                }
            }
        }
    }
}
fn value_text(value: &PluginValue) -> String {
    match value {
        PluginValue::Null => String::new(),
        PluginValue::String(s) => s.clone(),
        PluginValue::Number(n) => n.to_string(),
        PluginValue::Bool(b) => b.to_string(),
    }
}
fn scripts(c: &mut Canvas, r: Rect, rt: &PluginsRuntime, reg: &PluginRegistry) {
    let p = theme::get();
    if reg.custom_scripts.is_empty() {
        text(c, r, "Todavía no hay scripts.", 14., p.TEXT_DIM, false);
        return;
    }
    let range = rows(
        c,
        r,
        39.,
        reg.custom_scripts.len(),
        rt.first[Pane::Scripts as usize],
        Pane::Scripts,
    );
    for (row, i) in range.enumerate() {
        let s = &reg.custom_scripts[i];
        let y = r.y + row as f32 * 39.;
        let box_ = rect(r.x, y, r.w, 35.);
        fill(c, box_, p.accent(0.065));
        text(
            c,
            rect(
                r.x + 10.,
                y,
                r.w - if rt.can_manage() { 156. } else { 20. },
                35.,
            ),
            &s.name,
            14.,
            p.TEXT_HEAD,
            true,
        );
        if !rt.can_manage() {
            continue;
        }
        hit(c, box_, A::EditScript(i));
        button(
            c,
            rect(r.x + r.w - 137., y + 4., 60., 27.),
            "Editar",
            A::EditScript(i),
            false,
        );
        button(
            c,
            rect(r.x + r.w - 72., y + 4., 68., 27.),
            "Eliminar",
            A::DeleteScript(i),
            false,
        );
    }
}
fn code_fg() -> Color {
    paint::rgb(0xab, 0xb2, 0xbf)
}

fn token_color(category: HighlightCategory) -> Color {
    match category {
        HighlightCategory::Comment | HighlightCategory::Plain => {
            if category == HighlightCategory::Comment {
                paint::rgb(0x7f, 0x84, 0x8e)
            } else {
                code_fg()
            }
        }
        HighlightCategory::String => paint::rgb(0x98, 0xc3, 0x79),
        HighlightCategory::Number => paint::rgb(0xd1, 0x9a, 0x66),
        HighlightCategory::Keyword => paint::rgb(0xc6, 0x78, 0xdd),
        HighlightCategory::Function => paint::rgb(0x61, 0xaf, 0xef),
        HighlightCategory::Constant | HighlightCategory::Support => paint::rgb(0x56, 0xb6, 0xc2),
        HighlightCategory::Variable | HighlightCategory::Property => paint::rgb(0xe0, 0x6c, 0x75),
        HighlightCategory::Object | HighlightCategory::Type => paint::rgb(0xe5, 0xc0, 0x7b),
        HighlightCategory::Language => paint::rgb(0xe5, 0xc0, 0x7b),
        HighlightCategory::Operator => paint::rgb(0x56, 0xb6, 0xc2),
    }
}

pub(super) fn code_target(rt: &PluginsRuntime, r: Rect, mouse: (f32, f32)) -> (usize, usize) {
    (
        rt.code_top + ((mouse.1 - r.y - 4.).clamp(0., (r.h - 8.).max(0.)) / LINE) as usize,
        rt.code_left
            + ((mouse.0 - r.x - 8.).clamp(0., (r.w - 16.).max(0.)) / CELL).round() as usize,
    )
}
fn code(c: &mut Canvas, r: Rect, rt: &mut PluginsRuntime, focused: bool) {
    let rows = ((r.h - 8.) / LINE).max(1.) as usize;
    let cols = ((r.w - 16.) / CELL).max(1.) as usize;
    rt.fit_code(rows, cols);
    fill(c, r, paint::rgb(0x20, 0x24, 0x2b));
    if focused {
        c.ui.stroke_round(r.x, r.y, r.w, r.h, 6., 1., theme::get().ACCENT);
    }
    c.wheel_area(
        r,
        WheelArea::Plugins(Pane::Code),
        rt.line_starts.len().saturating_sub(rows),
    );
    let top = rt.code_top;
    let left = rt.code_left;
    let selection = rt.selection();
    c.ui.clip(r);
    for (row, &start) in rt.line_starts.iter().skip(top).take(rows).enumerate() {
        let end = rt
            .line_starts
            .get(top + row + 1)
            .map_or(rt.editor_code.len(), |i| i - 1);
        let mut token = rt.tokens.partition_point(|t| t.end <= start);
        let mut col = 0usize;
        let y = r.y + 4. + row as f32 * LINE;
        for (byte, ch) in rt.editor_code[start..end].char_indices() {
            if col >= left + cols {
                break;
            }
            let i = start + byte;
            while rt.tokens.get(token).is_some_and(|t| t.end <= i) {
                token += 1;
            }
            let advance = if ch == '\t' { 2 } else { 1 };
            if col >= left {
                let x = r.x + 8. + (col - left) as f32 * CELL;
                if focused && selection.as_ref().is_some_and(|s| s.contains(&i)) {
                    c.ui.fill_rect(x, y, CELL * advance as f32, LINE, theme::get().accent(0.36));
                }
                if !ch.is_whitespace() {
                    let mut buf = [0; 4];
                    c.ui.code_font().draw(
                        ch.encode_utf8(&mut buf),
                        x,
                        paint::baseline(y, LINE, 13.),
                        13,
                        rt.tokens
                            .get(token)
                            .map_or(code_fg(), |t| token_color(t.category)),
                    );
                }
            }
            col += advance;
        }
    }
    let (line, col) = rt.caret_grid();
    let caret_in = (top..top + rows).contains(&line) && (left..=left + cols).contains(&col);
    let cx = r.x + 8. + col.saturating_sub(left) as f32 * CELL;
    let cy = r.y + 4. + line.saturating_sub(top) as f32 * LINE;
    if focused && caret_in {
        c.ui.caret(cx, cy, LINE - 1., theme::get().ACCENT);
    }
    c.ui.unclip();
    let (line, col) = code_target(rt, r, c.mouse);
    hit(c, r, A::ClickCode { line, col });
    if focused && caret_in && rt.completion_open {
        let count = rt.completion_items.len().min(5).min((r.h / 21.) as usize);
        if count == 0 {
            return;
        }
        let first = (rt.completion_index + 1).saturating_sub(count);
        let h = count as f32 * 21.;
        let w = 195f32.min(r.w);
        let x = cx.clamp(r.x, r.x + r.w - w);
        let y = if cy + LINE + h < r.y + r.h {
            cy + LINE
        } else {
            (cy - h).max(r.y)
        };
        fill(c, rect(x, y, w, h), theme::get().PANEL_A);
        for (n, item) in rt
            .completion_items
            .iter()
            .skip(first)
            .take(count)
            .enumerate()
        {
            let i = first + n;
            let line = rect(x, y + n as f32 * 21., w, 21.);
            if i == rt.completion_index {
                fill(c, line, theme::get().accent(0.24));
            }
            text(
                c,
                rect(x + 6., line.y, w - 12., 21.),
                &item.label,
                12.,
                theme::get().TEXT_HEAD,
                false,
            );
            hit(c, line, A::ApplyCompletion(i));
        }
    }
}
fn editor(c: &mut Canvas, r: Rect, rt: &mut PluginsRuntime, focus: Focus) {
    let p = theme::get();
    text(
        c,
        rect(r.x, r.y, r.w, 17.),
        "Nombre",
        12.,
        p.TEXT_SOFT,
        true,
    );
    field(
        c,
        rect(r.x, r.y + 18., r.w, 28.),
        &rt.editor_name,
        "Mi script",
        focus == Focus::PluginScriptName,
        rt.select_field,
        A::FocusName,
    );
    let bottom = r.y + r.h - 30.;
    code(
        c,
        rect(r.x, r.y + 54., r.w, bottom - r.y - 62.),
        rt,
        focus == Focus::PluginScriptCode,
    );
    if r.w >= 440. {
        text(
            c,
            rect(r.x, bottom, r.w - 200., 30.),
            "Ctrl+Espacio · Sugerencias",
            12.,
            p.TEXT_DIM,
            false,
        );
    }
    button(
        c,
        rect(r.x + r.w - 176., bottom, 82., 30.),
        "Cancelar",
        A::CancelEditor,
        false,
    );
    button(
        c,
        rect(r.x + r.w - 88., bottom, 88., 30.),
        "Guardar",
        A::SaveScript,
        true,
    );
}

pub fn draw(c: &mut Canvas, rt: &mut PluginsRuntime, focus: Focus) {
    if !rt.visible {
        return;
    }
    let p = theme::get();
    let w = 752f32.min(c.width() - 12.);
    let h = 492f32.min(c.height() - 12.);
    let x = ((c.width() - w) / 2.).round();
    let y = ((c.height() - h) / 2.).round() + anim::enter("plugin-sheet", 8.);
    c.hit_blocker(0., 0., c.width(), c.height());
    c.ui.fill_rect(0., 0., c.width(), c.height(), Color::new(0., 0., 0., 0.56));
    c.ui.fill_round(x, y, w, h, 12., p.PANEL_A);
    c.ui.stroke_round(x, y, w, h, 12., 1., p.accent(0.32));
    let pad = 12.;
    let ix = x + pad;
    let iw = w - 2. * pad;
    let hy = y + 10.;
    let title = if rt.editing() {
        if !rt.new_draft {
            "Editar script"
        } else {
            "Nuevo script"
        }
    } else {
        "Plugins"
    };
    text(
        c,
        rect(ix, hy, iw - 70., 28.),
        title,
        19.,
        p.TEXT_HEAD,
        true,
    );
    if rt.can_manage() && !rt.editing() {
        button(
            c,
            rect(x + w - pad - 62., hy, 28., 28.),
            "+",
            A::NewScript,
            true,
        );
    }
    button(
        c,
        rect(x + w - pad - 28., hy, 28., 28.),
        "×",
        A::Close,
        false,
    );
    let mut by = hy + 39.;
    if !rt.editing() {
        let tab = match rt.page {
            Page::Scripts => 1,
            Page::Guide => 2,
            _ => 0,
        };
        button(
            c,
            rect(ix, by, 90., 26.),
            "Catálogo",
            A::Page(Page::Catalog),
            tab == 0,
        );
        button(
            c,
            rect(ix + 96., by, 94., 26.),
            "Mis scripts",
            A::Page(Page::Scripts),
            tab == 1,
        );
        button(
            c,
            rect(ix + 192., by, (iw - 192.).min(104.), 26.),
            "Guía API",
            A::Page(Page::Guide),
            tab == 2,
        );
        let slide = anim::to(anim::key("plugin-tab"), tab as f32, tab as f32, 24.);
        c.ui.fill_rect(ix + 7. + slide * 96., by + 26., 76., 2., p.ACCENT);
        by += 37.;
    }
    let notice = if rt.can_manage() {
        rt.notice.as_deref()
    } else {
        Some("Solo lectura · No eres el hoster de esta sala.")
    };
    if let Some(message) = notice {
        text(c, rect(ix, by, iw, 23.), message, 13., p.GOLD, false);
        by += 26.;
    }
    let r = rect(ix, by, iw, y + h - pad - by);
    if rt.editing() {
        editor(c, r, rt, focus);
        return;
    }
    if rt.page == Page::Guide {
        button(
            c,
            rect(r.x, r.y, r.w.min(155.), 25.),
            "Copiar ejemplo",
            A::CopyExample,
            false,
        );
        let r = rect(r.x, r.y + 31., r.w, r.h - 31.);
        let width = r.w as u32;
        if rt.guide.as_ref().is_none_or(|(w, _)| *w != width) {
            let doc = crate::content::plugins::scripts::ScriptDoc::new();
            let mut lines = Vec::new();
            guide_text(
                c,
                &mut lines,
                "Una guía práctica para crear scripts de sala. Las firmas muestran qué recibe cada evento; las descripciones explican cuándo usarlo.",
                r.w - 20.,
                12.5,
                GuideKind::Lead,
            );
            guide_text(
                c,
                &mut lines,
                "Flujo recomendado: copia el ejemplo, crea un script nuevo con + en tu sala y pégalo en el editor. Guarda y activa el script desde el Catálogo.",
                r.w - 28.,
                12.,
                GuideKind::Tip,
            );
            lines.push(GuideLine::new(GuideKind::Heading, "EJEMPLO · CONTADOR DE GOLES"));
            guide_text(
                c,
                &mut lines,
                "Declara variables y responde a eventos del partido. El ejemplo anuncia el equipo y el total de goles.",
                r.w - 20.,
                12.,
                GuideKind::Description,
            );
            guide_code(
                &mut lines,
                crate::content::plugins::scripts::GOAL_EXAMPLE.trim_end(),
                r.w - 28.,
                GuideKind::Code,
            );
            guide_text(
                c,
                &mut lines,
                "Ctrl + Espacio abre sugerencias · Ctrl + S guarda · Los scripts solo se ejecutan en una sala que administras.",
                r.w - 28.,
                12.,
                GuideKind::Tip,
            );
            for (section, entries) in [
                ("CICLO DE VIDA", doc.lifecycle),
                ("EVENTOS", doc.events),
                ("CONTEXTO Y VARIABLES", doc.context),
                ("API DE LA SALA", doc.room_api),
            ] {
                lines.push(GuideLine::new(GuideKind::Heading, section));
                for entry in entries {
                    guide_code(
                        &mut lines,
                        &entry.signature,
                        r.w - 28.,
                        GuideKind::Signature,
                    );
                    guide_text(
                        c,
                        &mut lines,
                        &entry.description,
                        r.w - 28.,
                        11.5,
                        GuideKind::Description,
                    );
                }
            }
            rt.guide = Some((width, lines));
        }
        let lines = &rt.guide.as_ref().unwrap().1;
        let row_h = 22.;
        let range = rows(
            c,
            r,
            row_h,
            lines.len(),
            rt.first[Pane::Guide as usize],
            Pane::Guide,
        );
        c.ui.clip(r);
        for (row, i) in range.enumerate() {
            let line = &lines[i];
            let row_rect = rect(r.x + 3., r.y + row_h * row as f32, r.w - 6., row_h - 2.);
            match line.kind {
                GuideKind::Lead => text(c, row_rect, &line.text, 12.5, p.TEXT_HEAD, true),
                GuideKind::Heading => {
                    fill(c, row_rect, p.accent(0.16));
                    text(c, rect(row_rect.x + 8., row_rect.y, row_rect.w - 16., row_rect.h), &line.text, 11., p.ACCENT_BRIGHT, true);
                }
                GuideKind::Signature => {
                    fill(c, row_rect, p.accent(0.07));
                    c.ui.code_font().draw(
                        &line.text,
                        row_rect.x + 8.,
                        paint::baseline(row_rect.y, row_rect.h, 12.),
                        12,
                        p.ACCENT_BRIGHT,
                    );
                }
                GuideKind::Description => text(c, rect(row_rect.x + 9., row_rect.y, row_rect.w - 18., row_rect.h), &line.text, 11.5, p.TEXT_MID, false),
                GuideKind::Code => {
                    fill(c, row_rect, p.strong(0.76));
                    c.ui.code_font().draw(
                        &line.text,
                        row_rect.x + 9.,
                        paint::baseline(row_rect.y, row_rect.h, 12.),
                        12,
                        paint::rgb(0x98, 0xc3, 0x79),
                    );
                }
                GuideKind::Tip => {
                    fill(c, row_rect, p.accent(0.10));
                    text(c, rect(row_rect.x + 8., row_rect.y, row_rect.w - 16., row_rect.h), &line.text, 11.5, p.TEXT_HEAD, false);
                }
            }
        }
        c.ui.unclip();
        return;
    }
    let reg = rt.catalog();
    if rt.page == Page::Scripts {
        scripts(c, r, rt, &reg);
    } else if iw < 470. {
        if rt.page == Page::Detail {
            button(
                c,
                rect(ix, by, 88., 24.),
                "‹ Catálogo",
                A::Page(Page::Catalog),
                false,
            );
            detail(c, rect(ix, by + 29., iw, r.h - 29.), rt, &reg, focus);
        } else {
            catalog(c, r, rt, &reg);
        }
    } else {
        let left = (iw * 0.39).min(264.);
        catalog(c, rect(ix, by, left, r.h), rt, &reg);
        c.ui.fill_rect(ix + left + 6., by, 1., r.h, p.accent(0.16));
        detail(
            c,
            rect(ix + left + 15., by, iw - left - 15., r.h),
            rt,
            &reg,
            focus,
        );
    }
}
