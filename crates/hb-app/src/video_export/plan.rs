use hb_proto::GoalMarker;

pub(super) const BOXES: [(u32, u32); 3] = [(1280, 720), (854, 480), (640, 360)];
pub(crate) const FPS: [u32; 5] = [60, 45, 30, 24, 15];
pub(super) fn fit((w, h): (u32, u32), index: usize) -> (u32, u32) {
    let (mw, mh) = BOXES[index];
    let k = (mw as f64 / w.max(1) as f64)
        .min(mh as f64 / h.max(1) as f64)
        .min(1.);

    let even = |v| ((v as f64 * k / 2.).floor() as u32 * 2).max(2);
    (even(w), even(h))
}
pub(super) struct Plan {
    segs: Vec<(u32, u32)>,
    step: u32,
    seg: usize,
    offset: u32,
    pub count: u64,
    pub done: u64,
}
impl Plan {
    pub fn new(end: u32, marks: &[GoalMarker], range: usize, from: f64, to: f64, fps: u32) -> Self {
        let mut segs: Vec<(u32, u32)> = Vec::new();
        if range == 2 {
            for m in marks {
                let g = m.frame_no.min(end);
                let s = g.saturating_sub(180);
                let e = g.saturating_add(180).min(end);
                if let Some(last) = segs
                    .last_mut()
                    .filter(|last| s <= last.1.saturating_add(36))
                {
                    last.1 = last.1.max(e);
                } else {
                    segs.push((s, e));
                }
            }
        } else if range == 1 {
            let tick = |sec: f64| ((sec * 60.).round() as u32).min(end);
            let s = tick(from);
            let e = if to > 0. { tick(to) } else { end };
            if e > s {
                segs.push((s, e));
            }
        }
        if segs.is_empty() {
            segs.push((0, end));
        }
        let step = (60. / f64::from(fps)).round().max(1.) as u32;
        let count = segs
            .iter()
            .map(|&(s, e)| u64::from((e - s).div_ceil(step).max(1)))
            .sum();
        Self {
            segs,
            step,
            seg: 0,
            offset: 0,
            count,
            done: 0,
        }
    }
    pub fn target(&self) -> Option<(u32, bool)> {
        let &(s, e) = self.segs.get(self.seg)?;
        Some((
            s.saturating_add(self.offset)
                .saturating_add(self.step)
                .min(e),
            self.offset == 0,
        ))
    }
    pub fn advance(&mut self) {
        let (s, e) = self.segs[self.seg];
        self.done += 1;
        self.offset = self.offset.saturating_add(self.step);
        if self.offset >= e - s {
            self.seg += 1;
            self.offset = 0;
        }
    }
}

