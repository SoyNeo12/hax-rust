#[path = "sprite_pages.rs"]
mod packed;
use packed::{EMOJI_KEYS, FLAG_KEYS, GRID, GUTTER};
pub use packed::{EMOJI_PAGES, FLAG_PAGES, SIDE};

pub fn sprite_for(code: u32) -> Option<usize> {
    EMOJI_KEYS.binary_search(&code).ok()
}

pub fn flag_sprite(first: u32, second: u32) -> Option<usize> {
    let letter = |c| {
        (0x1f1e6..=0x1f1ff)
            .contains(&c)
            .then(|| c - 0x1f1e6 + u32::from(b'A'))
    };
    FLAG_KEYS
        .binary_search(&(letter(first)? << 8 | letter(second)?))
        .ok()
}

pub fn cell(index: usize) -> (usize, usize, usize) {
    let local = index % (GRID * GRID);
    let pitch = SIDE + 2 * GUTTER;
    (
        index / (GRID * GRID),
        local % GRID * pitch + GUTTER,
        local / GRID * pitch + GUTTER,
    )
}

