use crate::{simulation::apply_frame, FrameRecord, LiveEvent};
use hb_core::Game;
use std::collections::VecDeque;

pub(crate) fn slot<'a>(
    records: impl Iterator<Item = &'a FrameRecord>,
    r: &mut FrameRecord,
) -> usize {
    let mut index = 0;
    for old in records {
        if old.frame > r.frame || old.frame == r.frame && old.delta > r.delta {
            break;
        }
        if old.frame == r.frame && old.delta == r.delta {
            r.delta = r.delta.saturating_add(1);
        }
        index += 1;
    }
    index
}

#[derive(Default)]
pub struct Timeline {
    pub frame: u32,
    count: u32,
    slot: u32,
    records: VecDeque<FrameRecord>,
    clocks: VecDeque<(u32, u32)>,
    confirmed: u32,
    pending: VecDeque<FrameRecord>,

    prefix: Option<Game>,
    horizon: Option<u32>,
}
impl Timeline {
    pub fn new(frame: u32, count: u32, slot: u32, queued: Vec<FrameRecord>) -> Self {
        let mut timeline = Self {
            frame,
            count,
            slot,
            confirmed: frame,
            ..Default::default()
        };
        for r in queued {
            timeline.receive(r);
        }
        timeline
    }

    pub fn received(&self) -> impl Iterator<Item = &FrameRecord> {
        self.records.iter()
    }
    pub fn predict_local(&mut self, r: FrameRecord) {
        if !predictable(&r.event) || r.frame < self.frame {
            return;
        }

        if self
            .pending
            .iter()
            .any(|pending| pending.id == r.id && pending.tick == r.tick)
        {
            return;
        }
        let index = self.pending.partition_point(|e| e.frame <= r.frame);
        self.invalidate_at(r.frame);
        self.pending.insert(index, r);
    }
    fn invalidate_at(&mut self, frame: u32) {
        if self
            .horizon
            .is_some_and(|h| frame <= self.frame.saturating_add(h))
        {
            self.horizon = None;
        }
    }
    pub fn receive(&mut self, mut r: FrameRecord) {

        let through = self.horizon.map(|h| self.frame.saturating_add(h));
        let mut corrected = false;
        self.pending.retain(|p| {
            let keep = p.id != r.id || p.tick != r.tick;
            corrected |= !keep && through.is_some_and(|end| p.frame <= end);
            keep
        });
        if corrected {
            self.horizon = None;
        }
        if predictable(&r.event) {
            self.invalidate_at(r.frame);
        }
        if r.frame < self.frame {
            return;
        }
        let i = slot(self.records.iter(), &mut r);
        self.records.insert(i, r);
        self.confirm();
    }
    pub fn clock(&mut self, frame: u32, count: u32) {
        if frame <= self.confirmed {
            return;
        }
        if self.clocks.len() >= 128 {
            self.clocks.pop_front();
        }
        self.clocks.push_back((frame, count));
        self.confirm();
    }
    fn confirm(&mut self) {
        let before = self.count.wrapping_add(self.slot);
        let confirmed = &mut self.confirmed;
        for &(frame, count) in &self.clocks {
            let n = self.records.partition_point(|r| r.frame < frame);
            if before.wrapping_add(n as u32) == count {
                *confirmed = (*confirmed).max(frame);
            }
        }
        self.clocks.retain(|(f, _)| *f > *confirmed);
    }
    pub fn pop_current(&mut self) -> Option<FrameRecord> {
        let r = self.records.front()?;
        if r.frame != self.frame || self.frame >= self.confirmed && r.delta > self.slot {
            return None;
        }
        self.horizon = None;
        self.slot = self.slot.wrapping_add(1);
        self.records.pop_front()
    }

    pub fn advance(&mut self) -> bool {
        if self.frame >= self.confirmed {
            return false;
        }
        self.count = self.count.wrapping_add(self.slot);
        self.slot = 0;
        self.frame += 1;
        self.horizon = None;
        while self.pending.front().is_some_and(|p| p.frame < self.frame) {
            self.pending.pop_front();
        }
        true
    }

    pub fn invalidate_view(&mut self) {
        self.horizon = None;
    }

    pub fn sample(&mut self, game: &Game, out: &mut Option<Game>, amount: f64) {
        let amount = amount.clamp(0., 120.);
        let whole = amount as u32;
        if whole == 0 {
            self.project(game.copy_for_view(out), amount);
            return;
        }
        if self.horizon != Some(whole) {
            if let Some(old) = self.horizon.filter(|&h| h < whole) {

                let g = self.prefix.as_mut().expect("cached whole ticks");
                g.tick();
                let end = self.frame.saturating_add(old);
                let a = self.records.partition_point(|r| r.frame <= end);
                let p = self.pending.partition_point(|r| r.frame <= end);
                prefix(
                    g,
                    end.saturating_add(1),
                    whole - old - 1,
                    self.records.range(a..),
                    self.pending.range(p..),
                );
            } else {
                let g = game.copy_for_view(&mut self.prefix);
                prefix(
                    g,
                    self.frame,
                    whole,
                    self.records.iter(),
                    self.pending.iter(),
                );
            }
            self.horizon = Some(whole);
        }
        self.prefix
            .as_ref()
            .unwrap()
            .copy_for_view(out)
            .step(amount.fract());
    }

    pub fn project(&self, scratch: &mut Game, amount: f64) {
        project(
            scratch,
            self.frame,
            amount,
            self.records.iter(),
            self.pending.iter(),
        );
    }
}

pub(crate) fn project<'a>(
    scratch: &mut Game,
    frame: u32,
    amount: f64,
    records: impl Iterator<Item = &'a FrameRecord>,
    pending: impl Iterator<Item = &'a FrameRecord>,
) {
    let amount = amount.clamp(0., 120.);
    if amount <= 0. {
        return;
    }
    prefix(scratch, frame, amount as u32, records, pending);
    scratch.step(amount.fract());
}
fn prefix<'a>(
    scratch: &mut Game,
    frame: u32,
    whole: u32,
    records: impl Iterator<Item = &'a FrameRecord>,
    pending: impl Iterator<Item = &'a FrameRecord>,
) {
    let mut auth = records.peekable();
    let mut local = pending.peekable();
    for offset in 0..=whole {
        let f = frame.saturating_add(offset);
        while auth.peek().is_some_and(|r| r.frame <= f) {
            let r = auth.next().unwrap();
            if predictable(&r.event) {
                apply_frame(scratch, r);
            }
        }
        while local.peek().is_some_and(|r| r.frame <= f) {
            apply_frame(scratch, local.next().unwrap());
        }
        if offset < whole {
            scratch.tick();
        }
    }
}
fn predictable(e: &LiveEvent) -> bool {
    matches!(e, LiveEvent::PlayerInput { .. } | LiveEvent::Pause { .. })
}

#[derive(Default)]
pub struct PingSamples {
    samples: Vec<(f64, f64, u8)>,
}
impl PingSamples {
    pub fn add(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        for (_, weight, age) in &mut self.samples {
            *weight *= 0.97;
            *age += 1;
        }
        if self.samples.len() == 50 {
            self.samples.retain(|&(_, _, age)| age < 50);
        }
        let i = self.samples.partition_point(|&(old, _, _)| old <= value);
        self.samples.insert(i, (value, 1., 0));
    }
    pub fn median(&self) -> f64 {
        let mid = self.samples.iter().map(|s| s.1).sum::<f64>() * 0.5;
        let mut w = 0.;
        for &(v, weight, _) in &self.samples {
            w += weight;
            if w >= mid {
                return v;
            }
        }
        0.
    }
}

