use super::local_storage;
use macroquad::prelude::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BallMode {
    Color,
    Image,
    Normal,
}

impl BallMode {
    pub const OPTIONS: [Self; 3] = [Self::Color, Self::Image, Self::Normal];

    pub fn load() -> Self {
        match local_storage::get("pandaBallMode").as_deref() {
            Some("color") => Self::Color,
            Some("image") => Self::Image,
            _ => Self::Normal,
        }
    }

    pub fn save(self) {
        let value = match self {
            Self::Color => "color",
            Self::Image => "image",
            Self::Normal => "normal",
        };
        local_storage::edit(|edit| edit.set("pandaBallMode", value));
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Color => "Color",
            Self::Image => "Imagen",
            Self::Normal => "Normal",
        }
    }
}

pub fn color() -> Color {
    let hex = local_storage::get("pandaBallColor").unwrap_or_else(|| "#ffffff".into());
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xffffff) & 0xffffff;
    Color::from_rgba(
        ((rgb >> 16) & 0xff) as u8,
        ((rgb >> 8) & 0xff) as u8,
        (rgb & 0xff) as u8,
        255,
    )
}

pub fn color_hex() -> String {
    local_storage::get("pandaBallColor").unwrap_or_else(|| "#ffffff".into())
}

pub fn set_color(hex: String) {
    local_storage::edit(|edit| edit.set("pandaBallColor", hex));
}
