//! Per-frame hints that let optional work yield to the frame that carries a key press.
//!
//! The time between reading a key and presenting the frame is what the player feels.
//! Work that does not influence that frame (backend polling, texture uploads, blur
//! refreshes) is postponed by a frame or two when a key edge is being processed.

use std::sync::atomic::{AtomicBool, Ordering};

static INPUT_FRAME: AtomicBool = AtomicBool::new(false);
static IN_MATCH: AtomicBool = AtomicBool::new(false);

/// The frame being built contains a player input change.
pub(crate) fn set_input_frame(on: bool) {
    INPUT_FRAME.store(on, Ordering::Relaxed);
}

pub(crate) fn input_frame() -> bool {
    INPUT_FRAME.load(Ordering::Relaxed)
}

/// A match is running on screen (room view or game view).
pub(crate) fn set_in_match(on: bool) {
    IN_MATCH.store(on, Ordering::Relaxed);
}

pub(crate) fn in_match() -> bool {
    IN_MATCH.load(Ordering::Relaxed)
}
