use std::collections::HashSet;
use std::sync::{OnceLock, RwLock};

use macroquad::prelude::{get_time, Color};

use super::paint;
#[path = "theme_preview.rs"]
mod preview;
use super::screens::Canvas;
use super::theme;
use super::theme_custom;
use super::theme_labels;
use super::Action;

#[derive(Clone, Debug, PartialEq)]
pub enum ThemeEditorAction {

    Edit(String),
    FocusName,
    EditVar(String),
    Done,
    Delete,

    DeleteRow(String),
    DragStart,
}

#[derive(Clone, Debug)]
enum Editing {
    Name,
    Var(String),
}

#[derive(Clone, Debug)]
struct Editor {
    id: String,
    name: String,
    vars: Vec<(String, String)>,
    editing: Option<Editing>,
    draft: String,
    confirm_until: f64,
    preview_scroll: f32,
    preview_target: f32,
    preview_scale: f32,
    preview_bounds: macroquad::prelude::Rect,
    preview_pos: Option<(f32, f32)>,
    drag_offset: Option<(f32, f32)>,
}

static EDITOR: OnceLock<RwLock<Option<Editor>>> = OnceLock::new();
static ROW_CONFIRM: OnceLock<RwLock<Option<(String, f64)>>> = OnceLock::new();

fn row_confirm() -> &'static RwLock<Option<(String, f64)>> {
    ROW_CONFIRM.get_or_init(|| RwLock::new(None))
}

fn lock() -> &'static RwLock<Option<Editor>> {
    EDITOR.get_or_init(|| RwLock::new(None))
}

fn read<T>(f: impl FnOnce(&Editor) -> T) -> Option<T> {
    let guard = lock().read().unwrap_or_else(|error| error.into_inner());
    guard.as_ref().map(f)
}

fn write<T>(f: impl FnOnce(&mut Editor) -> T) -> Option<T> {
    let mut guard = lock().write().unwrap_or_else(|error| error.into_inner());
    guard.as_mut().map(f)
}

pub fn is_open() -> bool {
    read(|_| ()).is_some()
}

fn load(id: &str) -> Option<Editor> {
    let theme = theme_custom::custom_themes()
        .into_iter()
        .find(|theme| theme.id == id)?;
    Some(Editor {
        id: theme.id,
        name: theme.name,
        vars: theme.vars,
        editing: None,
        draft: String::new(),
        confirm_until: 0.0,
        preview_scroll: 0.,
        preview_target: 0.,
        preview_scale: 1.0,
        preview_bounds: Default::default(),
        preview_pos: None,
        drag_offset: None,
    })
}

fn begin(id: &str) {
    if let Some(editor) = load(id) {
        theme::select(id);
        *lock().write().unwrap_or_else(|error| error.into_inner()) = Some(editor);
    }
}

pub fn open_new() -> Option<String> {
    let mut created = theme_custom::create_custom_theme("Mi tema", None);
    created.vars.clear();
    theme_custom::save_custom_theme(&created).ok()?;
    begin(&created.id);
    Some(created.id)
}

pub fn open_id(id: &str) {
    if id.starts_with("custom-") && theme_custom::custom_themes().iter().any(|t| t.id == id) {
        begin(id);
        return;
    }
    let name = theme_custom::all_themes()
        .into_iter()
        .find(|theme| theme.id == id)
        .map(|theme| theme.name)
        .unwrap_or_else(|| id.to_string());
    let copy = theme_custom::create_custom_theme(&format!("{name} (copia)"), Some(id));
    if theme_custom::save_custom_theme(&copy).is_ok() {
        begin(&copy.id);
    }
}

pub fn close() {
    *lock().write().unwrap_or_else(|error| error.into_inner()) = None;
}

fn patch_vars(vars: &mut Vec<(String, String)>, patch: &[(String, String)]) {
    for (key, value) in patch {
        if let Some(existing) = vars.iter_mut().find(|(k, _)| k == key) {
            existing.1 = value.clone();
        } else {
            vars.push((key.clone(), value.clone()));
        }
    }
}

fn parse_rgb(text: &str) -> Option<(u8, u8, u8)> {
    let parts: Vec<&str> = text.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        return None;
    }
    let mut rgb = [0_u8; 3];
    for (index, part) in parts.iter().enumerate() {
        let value = part.parse::<f64>().ok()?.round().clamp(0.0, 255.0) as u8;
        rgb[index] = value;
    }
    Some((rgb[0], rgb[1], rgb[2]))
}

pub fn hex_to_rgb(hex: &str) -> (u8, u8, u8) {
    let mut s = hex.trim().trim_start_matches('#').to_string();
    if s.len() == 3 {
        s = s.chars().flat_map(|c| [c, c]).collect();
    }
    if s.len() != 6 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return (136, 136, 136);
    }
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(&s[range], 16).unwrap_or(136);
    (channel(0..2), channel(2..4), channel(4..6))
}

fn to_hex(value: &str) -> String {
    let s = value.trim();
    if s.is_empty() {
        return "#888888".to_string();
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return format!("#{hex}");
        }
        if hex.len() == 3 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return format!(
                "#{}{}{}{}{}{}",
                &hex[0..1],
                &hex[0..1],
                &hex[1..2],
                &hex[1..2],
                &hex[2..3],
                &hex[2..3]
            );
        }
    }
    if let Some((r, g, b)) = parse_rgb(s) {
        return format!("#{r:02x}{g:02x}{b:02x}");
    }
    "#888888".to_string()
}

fn rgb_text(rgb: (u8, u8, u8)) -> String {
    format!("{}, {}, {}", rgb.0, rgb.1, rgb.2)
}

fn hex_color(hex: &str) -> Color {
    let (r, g, b) = hex_to_rgb(hex);
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

fn is_rgb_only(key: &str, known: &HashSet<String>) -> bool {
    key.ends_with("-rgb") && !known.contains(&key[..key.len() - 4])
}

#[derive(Clone, Debug, PartialEq)]
pub struct VarRow {
    pub key: String,
    pub label: String,
    pub hint: String,
    pub value: String,
    pub hex: String,
}

#[derive(Clone, Debug)]
pub struct EditorView {
    pub id: String,
    pub name: String,
    pub draft: String,
    pub editing_name: bool,
    pub editing_key: Option<String>,
    pub groups: Vec<(String, Vec<VarRow>)>,
    pub confirm_delete: bool,
}

pub fn editor_view() -> Option<EditorView> {
    read(|editor| {
        let editing_key = match editor.editing.as_ref() {
            Some(Editing::Var(key)) => Some(key.clone()),
            _ => None,
        };
        EditorView {
            id: editor.id.clone(),
            name: editor.name.clone(),
            draft: editor.draft.clone(),
            editing_name: matches!(editor.editing, Some(Editing::Name)),
            editing_key,
            groups: grouped_rows(editor),
            confirm_delete: editor.confirm_until > get_time(),
        }
    })
}

pub fn editor_content_height() -> Option<f32> {
    editor_view().map(|view| {
        236.0 + view.groups.iter().map(|(_, rows)| 32.0 + rows.len() as f32 * 48.0).sum::<f32>()
    })
}

fn grouped_rows(editor: &Editor) -> Vec<(String, Vec<VarRow>)> {
    let base = theme_custom::theme_vars("panda");
    let mut known: HashSet<String> = HashSet::new();
    let mut combined: Vec<String> = Vec::new();
    for (key, _) in base.iter().chain(editor.vars.iter()) {
        if key.starts_with("--panda-") && known.insert(key.clone()) {
            combined.push(key.clone());
        }
    }
    let show_row = |key: &str| !(key.ends_with("-rgb") && known.contains(&key[..key.len() - 4]));
    let row = |key: &str| {
        let value = editor
            .vars
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, value)| value.clone())
            .or_else(|| {
                base.iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, value)| value.clone())
            })
            .unwrap_or_default();
        VarRow {
            key: key.to_string(),
            label: theme_labels::editor_label(key),
            hint: theme_labels::var_hint(key),
            hex: to_hex(&value),
            value,
        }
    };

    let mut out = Vec::new();
    let mut grouped: HashSet<String> = HashSet::new();
    for (group, keys) in theme_labels::VAR_GROUPS {
        let rows: Vec<VarRow> = keys
            .iter()
            .filter(|key| known.contains(**key) && show_row(key))
            .map(|key| row(key))
            .collect();
        if rows.is_empty() {
            continue;
        }
        for key in *keys {
            grouped.insert((*key).to_string());
        }
        out.push((group.to_string(), rows));
    }
    let extra: Vec<VarRow> = combined
        .iter()
        .filter(|key| !grouped.contains(*key) && show_row(key))
        .map(|key| row(key))
        .collect();
    if !extra.is_empty() {
        out.push(("Otras variables".to_string(), extra));
    }
    out
}

fn apply_var_patch(id: &str, key: &str, text: &str) {
    let Some((r, g, b)) = parse_rgb(text).or_else(|| {
        let hex = text.trim();
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            Some(hex_to_rgb(hex))
        } else {
            None
        }
    }) else {
        return;
    };
    let known: HashSet<String> = theme_custom::theme_vars("panda")
        .into_iter()
        .map(|(key, _)| key)
        .collect();

    let patch = if is_rgb_only(key, &known) {
        vec![(key.to_string(), rgb_text((r, g, b)))]
    } else {
        vec![
            (key.to_string(), format!("#{r:02x}{g:02x}{b:02x}")),
            (format!("{key}-rgb"), rgb_text((r, g, b))),
        ]
    };
    if let Some(updated) = theme_custom::update_custom_theme(id, None, Some(patch.clone())) {
        write(|editor| {
            patch_vars(&mut editor.vars, &patch);
            if let Some(editing) = &editor.editing {
                if matches!(editing, Editing::Var(k) if k == key) {
                    editor.draft = text.to_string();
                }
            }
        });
        theme::set(&updated.id);
    }
}

pub fn type_char(ch: char) {
    if ch.is_control() {
        return;
    }
    let Some((id, editing, draft)) = write(|editor| {
        if let Some(editing) = &editor.editing {
            editor.draft.push(ch);
            (
                editor.id.clone(),
                Some(editing.clone()),
                editor.draft.clone(),
            )
        } else {
            (String::new(), None, String::new())
        }
    }) else {
        return;
    };
    match editing {
        Some(Editing::Name) => {
            if theme_custom::update_custom_theme(&id, Some(&draft), None).is_some() {
                write(|editor| editor.name = draft.clone());
            }
        }
        Some(Editing::Var(key)) => apply_var_patch(&id, &key, &draft),
        None => {}
    }
}

pub fn backspace() {
    let removed = write(|editor| {
        if editor.editing.is_some() {
            editor.draft.pop();
            true
        } else {
            false
        }
    });
    if removed != Some(true) {
        return;
    }
    let Some((id, editing, draft)) = read(|editor| {
        editor.editing.as_ref().map(|editing| {
            (
                editor.id.clone(),
                Some(editing.clone()),
                editor.draft.clone(),
            )
        })
    })
    .flatten() else {
        return;
    };
    match editing {
        Some(Editing::Name) => {
            if theme_custom::update_custom_theme(&id, Some(&draft), None).is_some() {
                write(|editor| editor.name = draft.clone());
            }
        }
        Some(Editing::Var(key)) => apply_var_patch(&id, &key, &draft),
        None => {}
    }
}

pub fn enter() {
    let Some((id, editing, draft)) = read(|editor| {
        editor.editing.as_ref().map(|editing| {
            (
                editor.id.clone(),
                Some(editing.clone()),
                editor.draft.clone(),
            )
        })
    })
    .flatten() else {
        return;
    };
    match editing {
        Some(Editing::Name) => {
            let _ = theme_custom::update_custom_theme(&id, Some(&draft), None);
        }
        Some(Editing::Var(key)) => apply_var_patch(&id, &key, &draft),
        None => {}
    }
    write(|editor| editor.editing = None);
}

pub fn cancel_edit() {
    write(|editor| editor.editing = None);
}

pub fn drag_start(mouse: (f32, f32)) {
    write(|editor| {
        let pos = (editor.preview_bounds.x, editor.preview_bounds.y);
        editor.preview_pos = Some(pos);
        editor.drag_offset = Some((mouse.0 - pos.0, mouse.1 - pos.1));
    });
}

pub fn drag(mouse: (f32, f32)) {
    write(|editor| {
        if let Some((dx, dy)) = editor.drag_offset {
            let x = (mouse.0 - dx).clamp(0.0, (paint::layout_width() - 30.).max(0.));
            let y = (mouse.1 - dy).clamp(0.0, (paint::layout_height() - 30.).max(0.));
            editor.preview_pos = Some((x, y));
        }
    });
}

pub fn end_drag() {
    write(|editor| editor.drag_offset = None);
}

pub fn is_dragging() -> bool {
    read(|editor| editor.drag_offset.is_some()).unwrap_or(false)
}

pub fn row_delete_label(id: &str) -> &'static str {
    let guard = row_confirm()
        .read()
        .unwrap_or_else(|error| error.into_inner());
    if guard
        .as_ref()
        .is_some_and(|(pending, until)| pending == id && *until > get_time())
    {
        "¿Seguro?"
    } else {
        "✕"
    }
}

pub fn apply(action: ThemeEditorAction, mouse: (f32, f32)) {
    match action {
        ThemeEditorAction::Edit(id) => open_id(&id),
        ThemeEditorAction::FocusName => {
            let draft = write(|editor| {
                editor.editing = Some(Editing::Name);
                editor.draft = editor.name.clone();
                editor.draft.clone()
            });
            if draft.is_none() {
                close();
            }
        }
        ThemeEditorAction::EditVar(key) => {
            let found = write(|editor| {
                let value = editor
                    .vars
                    .iter()
                    .find(|(k, _)| k == &key)
                    .map(|(_, value)| value.clone())
                    .unwrap_or_default();
                editor.editing = Some(Editing::Var(key));
                editor.draft = to_hex(&value);
            });
            if found.is_none() {
                close();
            }
        }
        ThemeEditorAction::Done => close(),
        ThemeEditorAction::Delete => {
            let confirmed = write(|editor| {
                if editor.confirm_until > get_time() {
                    editor.confirm_until = 0.0;
                    true
                } else {
                    editor.confirm_until = get_time() + 2.4;
                    false
                }
            });
            if confirmed == Some(true) {
                let id = read(|editor| editor.id.clone()).unwrap_or_default();
                theme_custom::delete_custom_theme(&id);
                close();
            }
        }
        ThemeEditorAction::DeleteRow(id) => {
            let confirmed = {
                let guard = row_confirm()
                    .read()
                    .unwrap_or_else(|error| error.into_inner());
                guard
                    .as_ref()
                    .is_some_and(|(pending, until)| pending == &id && *until > get_time())
            };
            if confirmed {
                *row_confirm()
                    .write()
                    .unwrap_or_else(|error| error.into_inner()) = None;
                theme_custom::delete_custom_theme(&id);
                if read(|editor| editor.id == id).unwrap_or(false) {
                    close();
                }
            } else {
                *row_confirm()
                    .write()
                    .unwrap_or_else(|error| error.into_inner()) = Some((id, get_time() + 2.4));
            }
        }
        ThemeEditorAction::DragStart => drag_start(mouse),
    }
}

fn settings_button(c: &mut Canvas, label: &str, x: f32, y: f32, w: f32, h: f32, action: Action) {
    let hover = c.hovered(x, y, w, h);
    c.ui.fill_round(
        x,
        y,
        w,
        h,
        8.0,
        if hover {
            theme::get().accent(0.18)
        } else {
            theme::get().accent(0.10)
        },
    );
    c.ui.stroke_round(x, y, w, h, 8.0, 1.0, theme::get().accent(0.38));
    c.ui.text_semibold(
        label,
        x + w / 2.0 - c.ui.width_semibold(label, 12.0) / 2.0,
        paint::baseline(y, h, 12.0),
        12.0,
        theme::get().TEXT_HEAD,
    );
    c.hit(x, y, w, h, action);
}

pub fn paint_editor(c: &mut Canvas, x: f32, w: f32, y: f32) -> f32 {
    let Some((name, draft_name, editing_name, groups)) = read(|editor| {
        (
            editor.name.clone(),
            editor.draft.clone(),
            matches!(editor.editing, Some(Editing::Name)),
            grouped_rows(editor),
        )
    }) else {
        return 0.0;
    };

    c.ui.text_semibold(
        "Editar tema",
        x + 4.0,
        paint::baseline(y, 24.0, 15.0),
        15.0,
        theme::get().TEXT_HEAD,
    );
    c.ui.fill_round(x, y + 34.0, w, 36.0, 9.0, theme::get().INPUT);
    c.ui.stroke_round(
        x,
        y + 34.0,
        w,
        36.0,
        9.0,
        if editing_name { 2.0 } else { 1.0 },
        if editing_name {
            theme::get().ACCENT
        } else {
            theme::get().accent(0.28)
        },
    );
    c.ui.text(
        if editing_name { &draft_name } else { &name },
        x + 12.0,
        paint::baseline(y + 34.0, 36.0, 13.0),
        13.0,
        theme::get().TEXT,
        false,
    );
    c.hit(
        x,
        y + 34.0,
        w,
        36.0,
        Action::ThemeEditor(ThemeEditorAction::FocusName),
    );

    let mut ry = y + 88.0;
    for (group, rows) in groups {
        c.ui.text_semibold(
            &group,
            x + 4.0,
            paint::baseline(ry, 24.0, 11.0),
            11.0,
            theme::get().TEXT_SOFT,
        );
        ry += 26.0;
        for row in rows {
            c.ui.text_semibold(
                &row.label,
                x + 10.0,
                paint::baseline(ry, 16.0, 12.0),
                12.0,
                theme::get().TEXT_HEAD,
            );
            if !row.hint.is_empty() {
                c.ui.text(
                    &row.hint,
                    x + 10.0,
                    paint::baseline(ry + 17.0, 14.0, 10.0),
                    10.0,
                    theme::get().TEXT_DIM,
                    false,
                );
            }
            let swatch_w = 30.0;
            let value_w = 128.0;
            let swatch_x = x + w - value_w - swatch_w - 18.0;
            c.ui.fill_round(swatch_x, ry + 3.0, swatch_w, 22.0, 5.0, hex_color(&row.hex));
            c.ui.stroke_round(
                swatch_x,
                ry + 3.0,
                swatch_w,
                22.0,
                5.0,
                1.0,
                theme::get().accent(0.42),
            );
            c.ui.text(
                &row.value,
                swatch_x + swatch_w + 8.0,
                paint::baseline(ry + 3.0, 22.0, 11.0),
                11.0,
                theme::get().TEXT_MID,
                false,
            );
            c.hit(
                x,
                ry,
                w,
                34.0,
                Action::ThemeEditor(ThemeEditorAction::EditVar(row.key)),
            );
            ry += 40.0;
        }
        ry += 6.0;
    }

    let btn_y = ry + 8.0;
    let bw = (w - 12.0) / 2.0;
    settings_button(
        c,
        "Listo",
        x,
        btn_y,
        bw,
        34.0,
        Action::ThemeEditor(ThemeEditorAction::Done),
    );
    let confirm = read(|editor| editor.confirm_until > get_time()).unwrap_or(false);
    settings_button(
        c,
        if confirm { "¿Seguro?" } else { "Eliminar" },
        x + bw + 12.0,
        btn_y,
        bw,
        34.0,
        Action::ThemeEditor(ThemeEditorAction::Delete),
    );
    (btn_y + 42.0) - y
}

pub(crate) fn external_preview_layout(
    width: f32,
    height: f32,
    header: f32,
    scale: f32,
) -> Option<(macroquad::prelude::Rect, f32, f32, f32)> {
    preview::external_layout(width, height, header, scale)
}

pub fn paint_preview(c: &mut Canvas, header: bool) {
    preview::paint(c, if header { 58. } else { 0. });
}
pub fn wheel(mouse: (f32, f32), delta: f32) -> bool {
    preview::scroll(mouse, delta)
}
pub fn tick(dt: f32, reduced: bool) {
    preview::tick(dt, reduced)
}
pub fn scroll_to(value: f32) {
    write(|e| {
        e.preview_scroll = value;
        e.preview_target = value;
    });
}

