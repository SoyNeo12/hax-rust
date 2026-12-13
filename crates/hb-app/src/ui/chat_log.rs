use super::chat::Kind;
use macroquad::prelude::Color;
use std::ops::{Deref, Range};
use unicode_linebreak::{linebreaks, BreakOpportunity};

pub struct ChatLine {
    pub(super) kind: Kind,
    pub text: String,
    pub color: Color,
    display: String,
    rows: Vec<Range<usize>>,
    height: f32,
}
impl ChatLine {
    pub(super) fn row(&self, i: usize) -> &str {
        &self.display[self.rows[i].clone()]
    }
    pub(super) fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub(super) fn start(&self, i: usize) -> usize {
        self.rows[i].start
    }
    pub(super) fn height(&self) -> f32 {
        self.height
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Metrics {
    pub width: f32,
    pub font: f32,
    pub density: usize,
    pub compact: bool,
}
impl Metrics {
    pub fn line_h(self) -> f32 {
        self.font
            * if self.compact || self.density == 0 {
                1.15
            } else if self.density == 2 {
                1.5
            } else {
                1.3
            }
    }
    pub fn inset(self, kind: Kind) -> (f32, f32) {
        let border = if matches!(kind, Kind::Announcement(_)) {
            3.
        } else {
            0.
        };
        match self.density {
            0 => (border + 6., 6.),
            2 => (border + 12., 12.),
            _ if border > 0. => (border + 5., 0.),
            _ => (0., 0.),
        }
    }
    pub fn pad_y(self) -> f32 {
        if self.density == 2 {
            4.
        } else {
            0.
        }
    }

    pub fn gap(self) -> f32 {
        if self.compact || self.density == 0 {
            0.
        } else if self.density == 2 {
            2.
        } else {
            3.
        }
    }
    pub fn end_margin(self) -> f32 {
        if self.density == 2 && !self.compact {
            2.
        } else {
            0.
        }
    }
}

fn collapse(text: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in text.chars() {

        if matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c') {
            space = !out.is_empty();
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    out
}

fn paragraph(
    rows: &mut Vec<Range<usize>>,
    base: usize,
    text: &str,
    width: f32,
    measure: &impl Fn(&str) -> f32,
) {
    if text.is_empty() {
        rows.push(base..base);
        return;
    }
    let (mut start, mut previous) = (0, 0);
    for (end, opportunity) in linebreaks(text) {
        let segment = &text[start..end];
        if previous > start && measure(segment.trim_end_matches([' ', '\t'])) > width {
            rows.push(
                base + start
                    ..base + start + text[start..previous].trim_end_matches([' ', '\t']).len(),
            );
            start = previous;
        }
        if opportunity == BreakOpportunity::Mandatory {
            rows.push(
                base + start
                    ..base
                        + start
                        + text[start..end]
                            .trim_end_matches([' ', '\t', '\u{2028}', '\u{2029}'])
                            .len(),
            );
            start = end;
        }
        previous = end;
    }
}
fn display_text(text: &str, kind: Kind) -> String {
    match kind {
        Kind::Announcement(_) => text.replace("\r\n", "\n").replace('\r', "\n"),
        Kind::Controls => text
            .split('\n')
            .map(collapse)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => collapse(text),
    }
}
fn wrap(rows: &mut Vec<Range<usize>>, text: &str, width: f32, measure: impl Fn(&str) -> f32) {
    rows.clear();
    let mut base = 0;
    for line in text.split_terminator('\n') {
        paragraph(rows, base, line, width, &measure);
        base += line.len() + 1;
    }
}

pub(super) type Point = (usize, usize);
fn follows(client_h: f32, scroll_h: f32, scroll_top: f32, hovered: bool) -> bool {
    !hovered || scroll_top + client_h - scroll_h >= -0.5 * client_h
}

#[derive(Default)]
pub(super) struct Log {
    entries: Vec<ChatLine>,
    first: usize,
    selection: Option<(Point, Point)>,
    pub selecting: bool,
    pub pointer: Option<Point>,
    metrics: Option<Metrics>,
    measured: usize,
    page: f32,
    content: f32,

    offset: f32,
    target: f32,
    pending_growth: usize,
    drag: Option<(f32, f32, f32)>,
}
impl Deref for Log {
    type Target = [ChatLine];
    fn deref(&self) -> &Self::Target {
        &self.entries
    }
}
impl Log {
    pub fn id(&self, index: usize) -> usize {
        self.first + index
    }
    pub fn has_selection(&self) -> bool {
        self.selection
            .is_some_and(|(a, b)| a != b && a.max(b).0 >= self.first)
    }
    pub fn deselect(&mut self) {
        self.selecting = false;
        self.selection = None;
    }
    pub fn select_paragraph(&mut self) -> bool {
        let Some((id, _)) = self.pointer else {
            return false;
        };
        let Some(line) = id.checked_sub(self.first).and_then(|i| self.entries.get(i)) else {
            return false;
        };
        self.selection = Some(((id, 0), (id, line.display.len())));
        self.selecting = false;
        true
    }
    pub fn select_all(&mut self) -> bool {
        let Some(last) = self.entries.last() else {
            return false;
        };
        self.selection = Some((
            (self.first, 0),
            (self.id(self.entries.len() - 1), last.display.len()),
        ));
        self.selecting = false;
        true
    }
    pub fn start_selection(&mut self) {
        self.selection = self.pointer.map(|p| (p, p));
        self.selecting = self.selection.is_some();
    }
    pub fn move_selection(&mut self, point: Option<Point>) {
        if let (true, Some((_, end)), Some(point)) =
            (self.selecting, self.selection.as_mut(), point)
        {
            *end = point;
        }
    }
    fn range(&self, id: usize, len: usize) -> Option<Range<usize>> {
        let (anchor, end) = self.selection?;
        let (a, b) = (anchor.min(end), anchor.max(end));
        if a == b || id < a.0 || id > b.0 {
            return None;
        }
        Some(if id == a.0 { a.1 } else { 0 }..if id == b.0 { b.1 } else { len })
    }
    pub fn highlight(&self, index: usize, row: usize) -> Option<Range<usize>> {
        let line = &self.entries[index];
        let r = self.range(self.id(index), line.display.len())?;
        let span = &line.rows[row];
        let a = r.start.max(span.start);
        let b = r.end.min(span.end);
        (a < b).then(|| a - span.start..b - span.start)
    }
    pub fn selected_text(&self) -> Option<String> {
        let mut parts = self
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, l)| l.display.get(self.range(self.id(i), l.display.len())?));
        let mut text = parts.next()?.to_owned();
        for part in parts {
            text.push('\n');
            text.push_str(part);
        }
        (!text.is_empty()).then_some(text)
    }
    pub fn invalidate_layout(&mut self) {
        self.metrics = None;
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn bottom(&mut self) {
        self.offset = 0.;
        self.target = 0.;
        self.pending_growth = 0;
    }
    pub fn push(&mut self, text: String, kind: Kind, color: Color, hovered: bool) {
        let gap = self.metrics.map_or(3., Metrics::gap);
        let follow = follows(
            self.page.round(),
            self.content.round().max(self.page.round()),
            -self.offset.max(self.target),
            hovered,
        );
        if follow {
            self.bottom();
        } else if self.offset.max(self.target) > 0. {
            self.pending_growth += 1;
        }

        if !self.entries.is_empty() {
            self.content += gap;
        }
        self.content += 18.;
        self.entries.push(ChatLine {
            display: display_text(&text, kind),
            kind,
            text,
            color,
            rows: Vec::new(),
            height: 18.,
        });
        let excess = self
            .entries
            .len()
            .saturating_sub(if follow { 50 } else { 100 });
        if excess != 0 {
            self.first += excess;
            for line in self.entries.drain(..excess) {
                self.content -= line.height + gap;
            }
            self.measured = self.measured.saturating_sub(excess);
            self.pending_growth = self.pending_growth.min(self.entries.len());
        }
    }
    pub fn layout(&mut self, metrics: Metrics, page: f32, measure: impl Fn(&str, bool) -> f32) {
        if self.metrics != Some(metrics) {
            self.measured = 0;
            self.metrics = Some(metrics);
        }
        if self.measured != self.entries.len() {
            for line in &mut self.entries[self.measured..] {
                let (left, right) = metrics.inset(line.kind);
                wrap(
                    &mut line.rows,
                    &line.display,
                    (metrics.width - left - right).max(1.),
                    |s| measure(s, line.kind.bold()),
                );
                let min_h: f32 = if matches!(line.kind, Kind::Announcement(_)) {
                    12.
                } else {
                    0.
                };
                line.height =
                    min_h.max(line.rows.len() as f32 * metrics.line_h()) + 2. * metrics.pad_y();
            }
            self.measured = self.entries.len();
            self.content = self.entries.iter().map(|l| l.height).sum::<f32>()
                + self.entries.len().saturating_sub(1) as f32 * metrics.gap()
                + 2. * metrics.end_margin();
            let growth = self
                .entries
                .iter()
                .rev()
                .take(self.pending_growth)
                .map(|l| l.height + metrics.gap())
                .sum::<f32>();
            self.offset += growth;
            self.target += growth;
            self.pending_growth = 0;
        }
        self.page = page.max(0.);
        self.offset = self.offset.clamp(0., self.max());
        self.target = self.target.clamp(0., self.max());
    }
    fn max(&self) -> f32 {
        (self.content - self.page).max(0.)
    }
    pub fn offset(&self) -> f32 {
        self.offset
    }
    pub fn scroll(&mut self, delta: f32) {
        self.target = (self.target + delta).clamp(0., self.max());
        if self.target == 0. {
            self.pending_growth = 0;
        }
    }
    pub fn animate(&mut self, dt: f32, reduced: bool) {
        self.offset = super::anim::scroll_position(self.offset, self.target, dt, reduced);
    }

    pub fn thumb(&self) -> Option<(f32, f32)> {
        (self.max() > 0. && self.page > 0.).then(|| {
            let h = (self.page * self.page / self.content)
                .max(12.)
                .min(self.page);
            ((self.page - h) * (1. - self.offset / self.max()), h)
        })
    }
    pub fn start_drag(&mut self, y: f32, track_y: f32) {
        if let Some((at, h)) = self.thumb() {
            let p = y - track_y;
            if p < at {
                self.scroll(self.page);
            } else if p > at + h {
                self.scroll(-self.page);
            } else if self.page > h {
                self.target = self.offset;
                self.drag = Some((y, self.offset, self.page - h));
            }
        }
    }
    pub fn drag(&mut self, y: f32, down: bool) -> bool {
        let Some((start, offset, travel)) = self.drag else {
            return false;
        };
        self.offset = (offset - (y - start) / travel * self.max()).clamp(0., self.max());
        self.target = self.offset;
        if self.offset == 0. {
            self.pending_growth = 0;
        }
        if !down {
            self.drag = None;
        }
        true
    }
}

