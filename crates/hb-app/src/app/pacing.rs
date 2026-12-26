use macroquad::miniquad::{self, graphics::raw_gl};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MENU_FPS: u32 = 240;
const MINIMIZED_IN_ROOM_FPS: u32 = 120;
const MINIMIZED_FPS: u32 = 30;
const SPIN: Duration = Duration::from_micros(if cfg!(windows) { 500 } else { 100 });

static PERIOD_NS: AtomicU64 = AtomicU64::new(0);
static FINISH_NS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static PRESENTED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn install() {
    miniquad::set_pre_poll_hook(before_poll);
}

pub(crate) fn set_limit(fps: u32) {
    let period = if fps == 0 {
        0
    } else {
        1_000_000_000 / u64::from(fps)
    };
    PERIOD_NS.store(period, Ordering::Relaxed);
}

pub(crate) fn presented_at() -> Instant {
    PRESENTED_AT.get().unwrap_or_else(Instant::now)
}

pub(crate) fn finish_wait() -> Duration {
    Duration::from_nanos(FINISH_NS.load(Ordering::Relaxed))
}

pub(crate) fn effective_limit(
    configured: u32,
    in_match: bool,
    in_room: bool,
    minimized: bool,
    exporting: bool,
) -> u32 {
    let cap = |limit: u32| {
        if configured == 0 {
            limit
        } else {
            configured.min(limit)
        }
    };
    if exporting {
        0
    } else if minimized {
        cap(if in_room {
            MINIMIZED_IN_ROOM_FPS
        } else {
            MINIMIZED_FPS
        })
    } else if configured == 0 && !in_match {
        MENU_FPS
    } else {
        configured
    }
}

fn before_poll() {
    let started = Instant::now();
    unsafe { raw_gl::glFinish() };
    let finished = Instant::now();
    FINISH_NS.store((finished - started).as_nanos() as u64, Ordering::Relaxed);
    PRESENTED_AT.set(Some(finished));

    let period = Duration::from_nanos(PERIOD_NS.load(Ordering::Relaxed));
    if period.is_zero() {
        DEADLINE.set(None);
        return;
    }
    let now = Instant::now();
    let deadline = DEADLINE.get().map_or(now, |last| (last + period).max(now));
    let sleep = deadline.saturating_duration_since(now).saturating_sub(SPIN);
    if !sleep.is_zero() {
        std::thread::sleep(sleep);
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
    DEADLINE.set(Some(deadline));
}
