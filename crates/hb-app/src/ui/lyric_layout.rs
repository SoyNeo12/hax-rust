use crate::content::music::types::LyricCue;
use std::ops::Range;
#[derive(Debug)]
pub struct Row {
    pub cue: usize,
    pub text: Range<usize>,
    pub y: f32,
    pub height: f32,
}
#[derive(Default, Debug)]
pub struct Lyrics {
    pub rows: Vec<Row>,
    pub cues: Vec<(f32, f32)>,
    pub height: f32,
    key: Option<(u64, usize)>,
}
impl Lyrics {
    pub fn update(
        &mut self,
        key: (u64, usize),
        cues: &[LyricCue],
        measure: impl Fn(&str, f32, bool) -> f32,
    ) {
        if self.key == Some(key) && self.cues.len() == cues.len() {
            return;
        }
        self.key = Some(key);
        self.rows.clear();
        self.cues.clear();
        let mut y = 20.;
        for (i, cue) in cues.iter().enumerate() {
            let synced = cue.t >= 0.;
            let size = if synced { 18. } else { 14.5 };
            let height = size * 1.34;
            let top = y;
            let (mut start, mut prev) = (0, 0);
            let mut row = |start: usize, end: usize| {
                self.rows.push(Row {
                    cue: i,
                    text: start..end,
                    y,
                    height,
                });
                y += height;
            };
            for (end, _) in unicode_linebreak::linebreaks(&cue.text) {
                if prev > start && measure(cue.text[start..end].trim(), size, synced) > 312. {
                    row(start, prev);
                    start = prev;
                }
                prev = end;
            }
            row(start, cue.text.len());
            self.cues.push((top, y));
            y += 18.;
        }
        self.height = y + 24.;
    }
}
