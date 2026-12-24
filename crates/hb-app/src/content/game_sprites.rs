use std::sync::OnceLock;

use macroquad::prelude::*;

static AURAS: OnceLock<Vec<OnceLock<Option<Texture2D>>>> = OnceLock::new();

static AURA_DRAGON: &[u8] = include_bytes!("../../images/esfera-del-dragon.png");
static AURA_PISTOLA: &[u8] = include_bytes!("../../images/pistola-sm.png");
static AURA_ILLUMINATI: &[u8] = include_bytes!("../../images/illuminati-sm.png");
static AURA_POKEBOLA: &[u8] = include_bytes!("../../images/pokebola-sm.png");
static AURA_RINNE: &[u8] = include_bytes!("../../images/rinne-sharingan-xs.png");
static AURA_PACMAN: &[u8] = include_bytes!("../../images/pacman.png");
static AURA_ALIEN: &[u8] = include_bytes!("../../images/alien-monster.png");
static AURA_DISCO: &[u8] = include_bytes!("../../images/disco-optico.png");
static AURA_RADIACION: &[u8] = include_bytes!("../../images/simbolo-radiacion.png");

pub(crate) fn typing_bytes() -> &'static [u8] {
    include_bytes!("../../images/field/typing.png")
}

pub fn typing() -> &'static Texture2D {
    static T: OnceLock<Texture2D> = OnceLock::new();
    T.get_or_init(|| {
        Texture2D::from_file_with_format(
            include_bytes!("../../images/field/typing.png"),
            Some(ImageFormat::Png),
        )
    })
}

pub fn aura_style_id(style: usize) -> &'static str {
    crate::content::settings::aura::AURA_STYLES
        .get(style)
        .map(|(id, _)| *id)
        .unwrap_or("classic")
}

pub(crate) fn aura_image_bytes(id: &str) -> Option<&'static [u8]> {
    Some(match id {
        "dragon" => AURA_DRAGON,
        "pistola" => AURA_PISTOLA,
        "illuminati" => AURA_ILLUMINATI,
        "pokebola" => AURA_POKEBOLA,
        "rinne-sharingan" => AURA_RINNE,
        "pacman" => AURA_PACMAN,
        "alien" => AURA_ALIEN,
        "disco" => AURA_DISCO,
        "radiacion" => AURA_RADIACION,
        _ => return None,
    })
}

pub fn aura_texture(style: usize) -> Option<Texture2D> {
    let id = aura_style_id(style);
    if id == "custom" {
        let uri = crate::content::local_storage::get("pandaAuraCustom")?;
        return crate::content::image_data::texture(&uri);
    }
    let bytes = aura_image_bytes(id)?;
    let cells = AURAS.get_or_init(|| (0..9).map(|_| OnceLock::new()).collect());
    let index = match id {
        "dragon" => 0,
        "pistola" => 1,
        "illuminati" => 2,
        "pokebola" => 3,
        "rinne-sharingan" => 4,
        "pacman" => 5,
        "alien" => 6,
        "disco" => 7,
        "radiacion" => 8,
        _ => return None,
    };
    let cell = cells.get(index)?;
    cell.get_or_init(|| {
        let image = image::load_from_memory(bytes).ok()?.to_rgba8();
        let (width, height) = image.dimensions();
        let texture = Texture2D::from_rgba8(width as u16, height as u16, &image);
        texture.set_filter(FilterMode::Linear);
        Some(texture)
    })
    .clone()
}

