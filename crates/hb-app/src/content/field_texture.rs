use hb_core::stadium::BackgroundKind;
use macroquad::miniquad::TextureWrap;
use macroquad::prelude::*;
use std::sync::OnceLock;

const GRASS: &[u8] = include_bytes!("../../images/field/grass.png");
const CONCRETE: &[u8] = include_bytes!("../../images/field/concrete.png");
const CONCRETE_SURROUND: &[u8] = include_bytes!("../../images/field/concrete2.png");

pub(crate) fn tile_bytes(kind: BackgroundKind) -> Option<&'static [u8]> {
    match kind {
        BackgroundKind::Grass => Some(GRASS),
        BackgroundKind::Hockey => Some(CONCRETE),
        BackgroundKind::None => None,
    }
}

pub(crate) fn hockey_surround_bytes() -> &'static [u8] {
    CONCRETE_SURROUND
}

pub fn tile(kind: BackgroundKind) -> Option<&'static Texture2D> {
    static TURF: OnceLock<Texture2D> = OnceLock::new();
    static ICE: OnceLock<Texture2D> = OnceLock::new();
    let (slot, bytes) = match kind {
        BackgroundKind::Grass => (&TURF, GRASS),
        BackgroundKind::Hockey => (&ICE, CONCRETE),
        BackgroundKind::None => return None,
    };
    Some(load_tile(slot, bytes))
}

pub fn hockey_surround() -> &'static Texture2D {
    static SLOT: OnceLock<Texture2D> = OnceLock::new();
    load_tile(&SLOT, include_bytes!("../../images/field/concrete2.png"))
}
fn load_tile(slot: &'static OnceLock<Texture2D>, bytes: &[u8]) -> &'static Texture2D {
    slot.get_or_init(|| {
        let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
        texture.set_filter(FilterMode::Linear);
        let id = texture.raw_miniquad_id();

        unsafe {
            macroquad::window::get_internal_gl()
                .quad_context
                .texture_set_wrap(id, TextureWrap::Repeat, TextureWrap::Repeat)
        };
        texture
    })
}
