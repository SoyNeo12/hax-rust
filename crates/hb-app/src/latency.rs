use std::sync::atomic::{AtomicBool, Ordering};

static INPUT_FRAME: AtomicBool = AtomicBool::new(false);
static IN_MATCH: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_input_frame(on: bool) {
    INPUT_FRAME.store(on, Ordering::Relaxed);
}

pub(crate) fn input_frame() -> bool {
    INPUT_FRAME.load(Ordering::Relaxed)
}

pub(crate) fn set_in_match(on: bool) {
    IN_MATCH.store(on, Ordering::Relaxed);
}

pub(crate) fn in_match() -> bool {
    IN_MATCH.load(Ordering::Relaxed)
}
