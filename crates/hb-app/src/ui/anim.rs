use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use std::time::Instant;

const EXPIRE: f64 = 0.25;
static REDUCED: AtomicBool = AtomicBool::new(false);

pub fn set_reduced(reduced: bool) {
    REDUCED.store(reduced, Ordering::Relaxed);
}

#[derive(Clone, Copy)]
struct Track {
    value: f32,
    seen: f64,
}

thread_local! {
    static CLOCK: Instant = Instant::now();
    static TRACKS: RefCell<HashMap<u64, Track>> = RefCell::new(HashMap::new());
}

pub fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

pub fn wave(phase: f32) -> f32 {
    if reduced() {
        0.5
    } else {
        0.5 + 0.5 * phase.sin()
    }
}

pub fn key(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

pub fn rect_key(salt: &str, x: f32, y: f32, w: f32) -> u64 {
    [x, y, w].iter().fold(key(salt), |hash, value| {
        (hash ^ value.round() as i64 as u64).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn approach(value: f32, target: f32, speed: f32, dt: f32) -> f32 {
    if value == target {
        return target;
    }
    let next = value + (target - value) * (1.0 - (-speed * dt.max(0.0)).exp());
    if (target - next).abs() < 0.001 {
        target
    } else {
        next
    }
}

pub(crate) fn scroll_position(value: f32, target: f32, dt: f32, reduced: bool) -> f32 {
    if reduced || (target - value).abs() <= 0.25 {
        target
    } else {
        approach(value, target, 16., dt)
    }
}
pub(crate) fn wheel_pixels(delta: f32, line: f32) -> f32 {
    if delta.abs() > 8. {
        delta
    } else {
        delta * line
    }
}

pub(crate) fn slide(phase: f32, open: bool, dt: f32, duration: f32, reduced: bool) -> f32 {
    if reduced {
        return if open { 1. } else { 0. };
    }
    (phase + if open { dt / duration } else { -dt / duration }).clamp(0., 1.)
}

pub fn to(key: u64, initial: f32, target: f32, speed: f32) -> f32 {
    if reduced() {
        return target;
    }
    let now = CLOCK.with(|clock| clock.elapsed().as_secs_f64());
    TRACKS.with(|tracks| {
        let mut tracks = tracks.borrow_mut();
        if tracks.len() > 2048 {
            tracks.retain(|_, track| now - track.seen < EXPIRE);
        }
        let track = tracks.entry(key).or_insert(Track {
            value: initial,
            seen: now,
        });
        if now - track.seen > EXPIRE {
            track.value = initial;
            track.seen = now;
        }
        let dt = (now - track.seen) as f32;
        track.value = approach(track.value, target, speed, dt);
        track.seen = now;
        track.value
    })
}

pub fn toggle(key: u64, on: bool) -> f32 {
    to(key, 0.0, if on { 1.0 } else { 0.0 }, 16.0)
}

pub fn enter(name: &str, distance: f32) -> f32 {
    ((1.0 - to(key(name), 0.0, 1.0, 14.0)) * distance).round()
}

