use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use macroquad::prelude::*;

use super::paint::{self, Ui};
use super::theme;
use super::Focus;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Nickname,
    Token,
    CreateName,
    CreatePass,
    RoomPassword,
    KickReason,
    HeaderLink,
    RoomSearch,
    ProfileSearch,
    FakePing,
    AuthName,
    AuthKey,
    MusicQuery,
}

impl Field {
    pub fn from_focus(focus: Focus) -> Option<Self> {
        match focus {
            Focus::Nickname => Some(Self::Nickname),
            Focus::Token => Some(Self::Token),
            Focus::CreateName => Some(Self::CreateName),
            Focus::CreatePass => Some(Self::CreatePass),
            Focus::RoomPassword => Some(Self::RoomPassword),
            Focus::KickReason => Some(Self::KickReason),
            Focus::HeaderLink => Some(Self::HeaderLink),
            Focus::RoomSearch => Some(Self::RoomSearch),
            Focus::ProfileSearch => Some(Self::ProfileSearch),
            Focus::FakePing => Some(Self::FakePing),
            Focus::AuthName => Some(Self::AuthName),
            Focus::AuthKey => Some(Self::AuthKey),
            Focus::MusicQuery => Some(Self::MusicQuery),
            _ => None,
        }
    }

    pub fn focus(self) -> Focus {
        match self {
            Self::Nickname => Focus::Nickname,
            Self::Token => Focus::Token,
            Self::CreateName => Focus::CreateName,
            Self::CreatePass => Focus::CreatePass,
            Self::RoomPassword => Focus::RoomPassword,
            Self::KickReason => Focus::KickReason,
            Self::HeaderLink => Focus::HeaderLink,
            Self::RoomSearch => Focus::RoomSearch,
            Self::ProfileSearch => Focus::ProfileSearch,
            Self::FakePing => Focus::FakePing,
            Self::AuthName => Focus::AuthName,
            Self::AuthKey => Focus::AuthKey,
            Self::MusicQuery => Focus::MusicQuery,
        }
    }

    pub(crate) fn font_size(self) -> f32 {
        match self {
            Self::RoomSearch | Self::ProfileSearch | Self::FakePing => 13.0,
            Self::AuthKey | Self::Token => 12.5,
            Self::AuthName => 13.5,
            _ => 14.0,
        }
    }

    fn max_units(self) -> usize {
        match self {
            Self::Nickname | Self::AuthName => super::layout::NICK_UNITS,
            Self::Token => 8192,
            Self::CreateName => 40,
            Self::CreatePass | Self::RoomPassword => 30,
            Self::KickReason => 140,
            Self::HeaderLink => 200,
            Self::RoomSearch | Self::ProfileSearch => 80,
            Self::MusicQuery => 120,
            Self::FakePing => 12,
            Self::AuthKey => 1024,
        }
    }

    pub(crate) fn padding(self) -> f32 {
        match self {
            Self::RoomSearch | Self::ProfileSearch | Self::FakePing | Self::AuthName
            | Self::AuthKey => 8.0,
            _ => 10.0,
        }
    }

    fn allows(self, ch: char, existing: &str) -> bool {
        if ch.is_control() {
            return false;
        }
        if self == Self::FakePing {
            return ch.is_ascii_digit() || (ch == '-' && existing.is_empty());
        }
        true
    }
}

#[derive(Clone)]
struct Layout {
    rect: Rect,
    text: String,
    font_size: f32,
    pad: f32,
    prefix: Vec<f32>,
}

#[derive(Default)]
struct State {
    field: Option<Field>,
    text: String,
    caret: usize,
    anchor: Option<usize>,
    dragging: bool,
    scroll: f32,
    blink: f32,
    prefix: Vec<f32>,
    layouts: HashMap<Field, Layout>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|state| f(&mut state.borrow_mut()))
}

fn state_selection(state: &State) -> Option<Range<usize>> {
    let a = state.anchor?;
    (a != state.caret).then_some(a.min(state.caret)..a.max(state.caret))
}

fn measure_prefix(ui: &Ui, text: &str, font: f32) -> Vec<f32> {
    let mut prefix = Vec::with_capacity(text.len() + 1);
    prefix.push(0.0);
    let mut w = 0.0;
    for (i, ch) in text.char_indices() {
        w += ui.width(&text[i..i + ch.len_utf8()], font, false);
        prefix.push(w);
    }
    prefix
}

fn update_scroll(state: &mut State, inner: f32) {
    let Some(field) = state.field else {
        return;
    };
    let pad = field.padding();
    let inner = (inner - pad * 2.0).max(1.0);
    let caret_x = state
        .prefix
        .get(state.caret.min(state.prefix.len().saturating_sub(1)))
        .copied()
        .unwrap_or(0.);
    if caret_x > state.scroll + inner {
        state.scroll = caret_x - inner;
    } else if caret_x < state.scroll {
        state.scroll = caret_x;
    }
    state.scroll = state.scroll.max(0.0);
}

pub fn sync_lite(focus: Focus, value: &str) {
    with(|state| {
        let field = Field::from_focus(focus);
        if state.field != field {
            state.field = field;
            state.text = value.to_string();
            state.caret = state.text.len();
            state.anchor = None;
            state.dragging = false;
            state.scroll = 0.;
            state.blink = 0.;
        } else if state.field.is_some() && state.text != value {
            state.text = value.to_string();
            state.caret = state.caret.min(state.text.len());
            state.anchor = None;
            state.dragging = false;
        }
    });
}

pub fn sync(focus: Focus, value: &str, ui: &Ui) {
    sync_lite(focus, value);
    with(|state| {
        if let Some(field) = state.field {
            state.prefix = measure_prefix(ui, &state.text, field.font_size());
            let inner = state
                .layouts
                .get(&field)
                .map_or(1000., |l| l.rect.w);
            update_scroll(state, inner);
        } else {
            state.prefix.clear();
        }
    });
}

pub fn layout(field: Field, rect: Rect, value: &str, ui: &Ui) {
    with(|state| {
        let font_size = field.font_size();
        let existing = state.layouts.get(&field);
        let prefix = if existing.is_some_and(|l| {
            l.rect == rect && l.font_size == font_size && l.text == value && !l.prefix.is_empty()
        }) {
            return;
        } else {
            measure_prefix(ui, value, font_size)
        };
        state.layouts.insert(
            field,
            Layout {
                rect,
                text: value.to_string(),
                font_size,
                pad: field.padding(),
                prefix,
            },
        );
    });
}

pub fn active_field() -> Option<Field> {
    with(|state| state.field)
}

pub fn text() -> String {
    with(|state| state.text.clone())
}

pub fn dragging() -> bool {
    with(|state| state.dragging && state.field.is_some())
}

pub fn selection() -> Option<Range<usize>> {
    with(|state| {
        let a = state.anchor?;
        (a != state.caret).then_some(a.min(state.caret)..a.max(state.caret))
    })
}

pub fn press(field: Field, x: f32, shift: bool) {
    with(|state| {
        let incoming = state
            .layouts
            .get(&field)
            .map(|l| l.text.clone())
            .unwrap_or_default();
        if state.field != Some(field) {
            state.field = Some(field);
            state.text = incoming;
            state.caret = state.text.len();
            state.anchor = None;
            state.scroll = 0.;
            state.blink = 0.;
        }
        let Some(l) = state.layouts.get(&field).cloned() else {
            return;
        };
        if state.text != l.text {
            state.text = l.text;
            state.caret = state.text.len();
            state.anchor = None;
            state.scroll = 0.;
        }
        state.prefix = l.prefix;
        let pos = byte_at_x(&state.prefix, x - l.rect.x - l.pad + state.scroll);
        if shift {
            state.anchor.get_or_insert(state.caret);
        } else {
            state.anchor = Some(pos);
        }
        state.caret = pos;
        state.dragging = true;
        state.blink = 0.;
        update_scroll(state, l.rect.w);
    });
}

pub fn drag(x: f32, down: bool) {
    with(|state| {
        if !state.dragging || !down {
            state.dragging &= down;
            return;
        }
        let Some(field) = state.field else {
            return;
        };
        let Some(l) = state.layouts.get(&field).cloned() else {
            return;
        };
        if state.text != l.text {
            state.dragging = false;
            return;
        }
        state.prefix = l.prefix;
        let pos = byte_at_x(&state.prefix, x - l.rect.x - l.pad + state.scroll);
        state.caret = pos;
        state.blink = 0.;
        update_scroll(state, l.rect.w);
    });
}

pub fn release() {
    with(|state| state.dragging = false);
}

fn byte_at_x(prefix: &[f32], x: f32) -> usize {
    let n = prefix.len().saturating_sub(1);
    for i in 0..n {
        if x < (prefix[i] + prefix[i + 1]) * 0.5 {
            return i;
        }
    }
    n
}

pub fn select_all() -> bool {
    with(|state| {
        if state.field.is_none() {
            return false;
        }
        state.dragging = false;
        state.anchor = Some(0);
        state.caret = state.text.len();
        state.blink = 0.;
        true
    })
}

pub fn select_word() -> bool {
    with(|state| {
        if state.field.is_none() {
            return false;
        }
        let bytes = state.text.as_bytes();
        let mut start = state.caret.min(bytes.len());
        let mut end = start;
        let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        while start > 0 && is_word(bytes[start - 1]) {
            start -= 1;
        }
        while end < bytes.len() && is_word(bytes[end]) {
            end += 1;
        }
        if start == end {
            start = state.caret.min(bytes.len());
            while start > 0 && !state.text.is_char_boundary(start) {
                start -= 1;
            }
            end = start;
            while end < bytes.len() && !state.text.is_char_boundary(end) {
                end += 1;
            }
            if end == start && end < bytes.len() {
                end += state.text[end..].chars().next().map_or(0, char::len_utf8);
            }
        }
        state.anchor = Some(start);
        state.caret = end;
        state.dragging = false;
        state.blink = 0.;
        true
    })
}

pub fn copy() -> bool {
    with(|state| {
        let Some(a) = state.anchor else {
            return false;
        };
        if a == state.caret {
            return false;
        }
        let r = a.min(state.caret)..a.max(state.caret);
        crate::platform::clipboard_set(&state.text[r]);
        true
    })
}

pub fn cut(ui: &Ui) -> bool {
    if !copy() {
        return false;
    }
    replace(ui, "")
}

pub fn paste(text: &str, ui: &Ui) -> bool {
    let clean: String = text
        .lines()
        .flat_map(|line| std::iter::once(' ').chain(line.chars()))
        .skip(1)
        .collect();
    replace(ui, &clean)
}

pub fn insert_char(ch: char, ui: &Ui) -> bool {
    with(|state| {
        let Some(field) = state.field else {
            return false;
        };
        if !field.allows(ch, &state.text) {
            return false;
        }
        let mut buf = [0u8; 4];
        replace_inner(state, field, ui, ch.encode_utf8(&mut buf))
    })
}

pub fn replace(ui: &Ui, insert: &str) -> bool {
    with(|state| {
        let Some(field) = state.field else {
            return false;
        };
        replace_inner(state, field, ui, insert)
    })
}

fn replace_inner(state: &mut State, field: Field, ui: &Ui, insert: &str) -> bool {
    let range = state_selection(state)
        .unwrap_or(state.caret.min(state.text.len())..state.caret.min(state.text.len()));
    let filtered: String = insert
        .chars()
        .filter(|ch| field.allows(*ch, &state.text[..range.start]))
        .collect();
    let units = state.text.encode_utf16().count()
        - state.text[range.clone()].encode_utf16().count()
        + filtered.encode_utf16().count();
    if units > field.max_units() {
        return false;
    }
    let start = range.start;
    state.text.replace_range(range, &filtered);
    state.caret = start + filtered.len();
    state.anchor = None;
    state.dragging = false;
    state.prefix = measure_prefix(ui, &state.text, field.font_size());
    let inner = state.layouts.get(&field).map_or(1000., |l| l.rect.w);
    update_scroll(state, inner);
    state.blink = 0.;
    true
}

pub fn erase(forward: bool, ui: &Ui) -> bool {
    with(|state| {
        let Some(field) = state.field else {
            return false;
        };
        state.caret = state.caret.min(state.text.len());
        let range = if let Some(r) = state_selection(state) {
            r
        } else if forward {
            let end = state.text[state.caret..]
                .chars()
                .next()
                .map_or(state.caret, |ch| state.caret + ch.len_utf8());
            state.caret..end
        } else {
            let start = state.text[..state.caret]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);
            start..state.caret
        };
        if range.is_empty() {
            return false;
        }
        let start = range.start;
        state.text.replace_range(range, "");
        state.caret = start;
        state.anchor = None;
        state.dragging = false;
        state.prefix = measure_prefix(ui, &state.text, field.font_size());
        let inner = state.layouts.get(&field).map_or(1000., |l| l.rect.w);
        update_scroll(state, inner);
        state.blink = 0.;
        true
    })
}

pub fn move_caret(dir: i32, to_end: bool, extend: bool, word: bool, ui: &Ui) -> bool {
    with(|state| {
        let Some(field) = state.field else {
            return false;
        };
        state.dragging = false;
        if extend {
            state.anchor.get_or_insert(state.caret);
        } else {
            state.anchor = None;
        }
        let next = if to_end {
            if dir < 0 { 0 } else { state.text.len() }
        } else if word {
            word_edge(&state.text, state.caret, dir)
        } else if dir < 0 {
            state.text[..state.caret]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i)
        } else {
            state.caret
                + state.text[state.caret..]
                    .chars()
                    .next()
                    .map_or(0, char::len_utf8)
        };
        state.caret = next;
        state.prefix = measure_prefix(ui, &state.text, field.font_size());
        let inner = state.layouts.get(&field).map_or(1000., |l| l.rect.w);
        update_scroll(state, inner);
        state.blink = 0.;
        true
    })
}

fn word_edge(text: &str, caret: usize, dir: i32) -> usize {
    let bytes = text.as_bytes();
    let mut i = caret.min(bytes.len());
    let is_word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if dir < 0 {
        while i > 0 && !bytes[i - 1].is_ascii_whitespace() && !is_word(bytes[i - 1]) {
            i -= 1;
        }
        while i > 0 && !is_word(bytes[i - 1]) {
            i -= 1;
        }
        while i > 0 && is_word(bytes[i - 1]) {
            i -= 1;
        }
    } else {
        while i < bytes.len() && is_word(bytes[i]) {
            i += 1;
        }
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !is_word(bytes[i]) {
            i += 1;
        }
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
    }
    i
}

pub fn tick(dt: f32) {
    with(|state| state.blink = (state.blink + dt.max(0.)) % 1.0);
}

pub fn paint(ui: &Ui, field: Field, rect: Rect) {
    if rect.w <= 1. || rect.h <= 1. {
        return;
    }
    with(|state| {
        if state.field != Some(field) {
            return;
        }
        if state.prefix.is_empty() {
            state.prefix = measure_prefix(ui, &state.text, field.font_size());
        }
        let pad = field.padding();
        let inner = (rect.w - pad * 2.0).max(1.);
        let p = theme::get();
        ui.clip(Rect::new(rect.x + pad - 2., rect.y + 1., inner + 4., rect.h - 2.));
        if let Some(r) = state_selection(state) {
            let left = state.prefix[r.start.min(state.prefix.len() - 1)] - state.scroll;
            let right = state.prefix[r.end.min(state.prefix.len() - 1)] - state.scroll;
            ui.fill_rect(
                rect.x + pad + left,
                rect.y + 3.,
                (right - left).max(1.),
                (rect.h - 6.).max(1.),
                p.accent(0.42),
            );
        }
        if state.blink < 0.62 {
            let x = state.prefix[state.caret.min(state.prefix.len() - 1)] - state.scroll;
            ui.caret(
                rect.x + pad + x + 1.,
                rect.y + 4.,
                (rect.h - 8.).max(1.),
                p.TEXT_HEAD,
            );
        }
        ui.unclip();
    });
}

pub fn draw(
    ui: &Ui,
    field: Field,
    rect: Rect,
    value: &str,
    font: f32,
    pad: f32,
    placeholder: Option<&str>,
    ink: Color,
    focused: bool,
) {
    layout(field, rect, value, ui);
    let active = focused && active_field() == Some(field);
    let shown = if active { text() } else { value.to_string() };
    let (display, color) = if shown.is_empty() {
        (placeholder.unwrap_or("").to_string(), theme::get().TEXT_DIM)
    } else {
        (shown, ink)
    };
    let left = rect.x + pad;
    let inner = (rect.w - pad * 2.).max(1.);
    if active {
        let caret_x = with(|state| {
            state.prefix.get(state.caret.min(state.prefix.len().saturating_sub(1)))
                .copied()
                .unwrap_or(0.)
                - state.scroll
        });
        let text_x = left - (caret_x - inner + 2.).max(0.);
        ui.clip(Rect::new(left - 2., rect.y + 1., inner + 4., rect.h - 2.));
        ui.text(&display, text_x, paint::baseline(rect.y, rect.h, font), font, color, false);
        ui.unclip();
        paint(ui, field, rect);
    } else {
        ui.clip(Rect::new(left - 2., rect.y + 1., inner + 4., rect.h - 2.));
        ui.text(&display, left, paint::baseline(rect.y, rect.h, font), font, color, false);
        ui.unclip();
    }
}
