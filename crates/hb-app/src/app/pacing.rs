//! Frame pacing built around input latency.
//!
//! The hook runs inside miniquad's loop, after `SwapBuffers` and before OS events
//! are read, so the order of a frame is: swap, drain GPU, wait, read input,
//! simulate, draw, swap. Waiting anywhere else makes the input stale.

use macroquad::miniquad::{self, graphics::raw_gl};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Cap for menus when the user chose "Unlimited": no visible difference, far less CPU/GPU heat.
const MENU_FPS: u32 = 240;
const MINIMIZED_IN_ROOM_FPS: u32 = 120;
const MINIMIZED_FPS: u32 = 30;

/// Final part of each wait that is spun instead of slept, to absorb timer jitter.
const SPIN: Duration = Duration::from_micros(if cfg!(windows) { 500 } else { 100 });

static PERIOD_NS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static PRESENTED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

pub(crate) fn install() {
    miniquad::set_pre_poll_hook(before_poll);
}

/// Frames per second to hold; 0 means unlimited.
pub(crate) fn set_limit(fps: u32) {
    let period = if fps == 0 {
        0
    } else {
        1_000_000_000 / u64::from(fps)
    };
    PERIOD_NS.store(period, Ordering::Relaxed);
}

/// When the previous frame finished on the GPU.
pub(crate) fn presented_at() -> Instant {
    PRESENTED_AT.get().unwrap_or_else(Instant::now)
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
    // Keeps the driver from queueing frames ahead (the main source of lag when GPU bound).
    unsafe { raw_gl::glFinish() };
    PRESENTED_AT.set(Some(Instant::now()));

    let period = Duration::from_nanos(PERIOD_NS.load(Ordering::Relaxed));
    if period.is_zero() {
        DEADLINE.set(None);
        return;
    }
    let now = Instant::now();
    // Deadlines advance by exact periods so oversleeping does not accumulate;
    // a late frame restarts the schedule instead of bursting to catch up.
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
