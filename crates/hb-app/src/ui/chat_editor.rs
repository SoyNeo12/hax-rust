use hb_proto::live::PLAYER_CHAT_UNITS;

pub(super) const PAGE: usize = 8;
#[derive(Default)]
pub(super) struct Editor {
    text: String,
    caret: usize,
    pub dragging: bool,
    anchor: Option<usize>,
    start: usize,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub scroll: usize,
    width: std::cell::OnceCell<f32>,
}
pub(super) struct Row {
    score: usize,
    pub label: String,
    insert: String,
}

fn canonical(unit: u16) -> u16 {
    let Some(c) = char::from_u32(u32::from(unit)) else {
        return unit;
    };
    let mut upper = c.to_uppercase();
    let c = upper.next().unwrap();
    if upper.next().is_some() || (unit >= 128 && c.is_ascii()) {
        unit
    } else {
        u16::try_from(c as u32).unwrap_or(unit)
    }
}

fn score(name: &str, needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    let mut matched = 0;
    for (i, u) in name.encode_utf16().enumerate() {
        if matches!(u, 10 | 13 | 0x2028 | 0x2029) {
            matched = 0;
        } else if canonical(u) == needle[matched] {
            matched += 1;
            if matched == needle.len() {
                return Some(i + 1);
            }
        }
    }
    None
}
pub(super) fn byte_at_x(text: &str, x: f32, width: impl Fn(&str) -> f32) -> usize {
    let mut last = 0.;
    for (i, ch) in text.char_indices() {
        let right = width(&text[..i + ch.len_utf8()]);
        if x < (last + right) * 0.5 {
            return i;
        }
        last = right;
    }
    text.len()
}
impl Editor {
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn before_caret(&self) -> &str {
        &self.text[..self.caret]
    }
    pub fn selection(&self) -> Option<std::ops::Range<usize>> {
        let a = self.anchor?;
        (a != self.caret).then_some(a.min(self.caret)..a.max(self.caret))
    }
    pub fn select_all(&mut self) {
        self.dragging = false;
        self.anchor = Some(0);
        self.caret = self.text.len();
        self.dismiss();
    }
    pub fn insert(&mut self, ch: char) -> bool {
        self.dragging = false;
        let range = self.selection().unwrap_or(self.caret..self.caret);
        if self.text.encode_utf16().count() - self.text[range.clone()].encode_utf16().count()
            + ch.len_utf16()
            > PLAYER_CHAT_UNITS
        {
            return false;
        }
        let start = range.start;
        self.text.replace_range(range, ch.encode_utf8(&mut [0; 4]));
        self.caret = start + ch.len_utf8();
        self.anchor = None;
        true
    }
    pub fn erase(&mut self, forward: bool) -> bool {
        self.dragging = false;
        let (a, b) = if let Some(r) = self.selection() {
            (r.start, r.end)
        } else if forward {
            (self.caret, self.next())
        } else {
            (self.prev(), self.caret)
        };
        self.anchor = None;
        if a == b {
            return false;
        }
        self.text.replace_range(a..b, "");
        self.caret = a;
        true
    }
    pub fn place(&mut self, pos: usize) {
        self.dragging = false;
        if self.text.is_char_boundary(pos) {
            self.anchor = None;
            self.caret = pos;
            self.dismiss();
        }
    }
    pub fn begin_drag(&mut self, pos: usize) {
        self.place(pos);
        self.anchor = Some(self.caret);
        self.dragging = true;
    }
    pub fn drag_to(&mut self, pos: usize, down: bool) {
        if self.dragging && self.text.is_char_boundary(pos) {
            self.caret = pos;
        }
        self.dragging &= down;
    }

    pub fn hit(&self, x: f32, width: impl Fn(&str) -> f32) -> usize {
        byte_at_x(&self.text, x, width)
    }
    pub fn menu_width(&self, width: impl Fn(&str) -> f32) -> f32 {
        *self
            .width
            .get_or_init(|| self.rows.iter().map(|r| width(&r.label)).fold(0., f32::max) + 35.)
    }
    fn prev(&self) -> usize {
        self.before_caret()
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }
    fn next(&self) -> usize {
        self.caret
            + self.text[self.caret..]
                .chars()
                .next()
                .map_or(0, char::len_utf8)
    }

    pub fn move_with_selection(&mut self, dir: i32, to_end: bool, extend: bool) {
        self.dragging = false;
        if extend {
            self.anchor.get_or_insert(self.caret);
        } else if let Some(r) = self.selection() {
            self.anchor = None;
            if !to_end {
                self.place(if dir < 0 { r.start } else { r.end });
                return;
            }
        } else {
            self.anchor = None;
        }
        self.caret = match (dir < 0, to_end) {
            (true, true) => 0,
            (false, true) => self.text.len(),
            (true, false) => self.prev(),
            (false, false) => self.next(),
        };
        self.dismiss();
    }
    pub fn dismiss(&mut self) -> bool {
        let open = !self.rows.is_empty();
        self.rows.clear();
        self.width.take();
        self.selected = 0;
        self.scroll = 0;
        open
    }
    pub fn refresh<'a>(&mut self, roster: impl Iterator<Item = (u32, &'a str)>) {
        self.dismiss();
        let before = &self.text[..self.caret];
        let Some(start) = before.rfind(['#', '@']) else {
            return;
        };
        let term = &before[start + 1..];
        if term.chars().any(crate::content::plugins::js::whitespace) {
            return;
        }
        self.start = start;
        let by_id = before.as_bytes()[start] == b'#';
        let needle: Vec<_> = term.encode_utf16().map(canonical).collect();
        self.rows.extend(roster.filter_map(|(id, name)| {
            Some(Row {
                score: score(name, &needle)?,
                label: if by_id {
                    format!("({id}) {name}")
                } else {
                    name.into()
                },
                insert: if by_id {
                    format!("#{id} ")
                } else {
                    format!("@{} ", name.replace(' ', "_"))
                },
            })
        }));
        self.rows.sort_by_key(|r| r.score);
    }
    pub fn select(&mut self, dir: i32) {
        if self.rows.is_empty() {
            return;
        }
        self.selected =
            (self.selected as i64 + i64::from(dir)).rem_euclid(self.rows.len() as i64) as usize;
        self.scroll = self
            .scroll
            .clamp((self.selected + 1).saturating_sub(PAGE), self.selected);
    }
    pub fn wheel(&mut self, dir: i32) {
        self.scroll = self
            .scroll
            .saturating_add_signed(dir as isize)
            .min(self.rows.len().saturating_sub(PAGE));
    }
    pub fn accept(&mut self, index: usize) -> bool {
        self.anchor = None;
        let Some(row) = self.rows.get(index) else {
            return false;
        };
        self.text.replace_range(self.start..self.caret, &row.insert);
        self.caret = self.start + row.insert.len();
        self.dismiss();
        true
    }
    pub fn take(&mut self) -> String {
        self.dragging = false;
        self.anchor = None;
        self.caret = 0;
        self.dismiss();
        std::mem::take(&mut self.text)
    }
}

