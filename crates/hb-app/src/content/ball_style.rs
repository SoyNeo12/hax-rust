//! Ball appearance: plain disc colour ("Normal"), custom colour, or uploaded image.
//!
//! The style is read on every rendered frame, so it is cached and only re-read when
//! `local_storage::match_image_revision()` changes (any ball key bumps it).

use super::local_storage;
use macroquad::prelude::Color;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Mutex;

const DEFAULT_HEX: &str = "#ffffff";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BallMode {
    Color,
    Image,
    Normal,
}

impl BallMode {
    pub const OPTIONS: [Self; 3] = [Self::Color, Self::Image, Self::Normal];

    /// Current mode (cheap enough to call every frame: it reads a cache).
    pub fn load() -> Self {
        style().mode
    }

    fn read() -> Self {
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

/// Everything the renderer needs to paint the ball.
#[derive(Clone, Copy, Debug)]
pub struct BallStyle {
    pub mode: BallMode,
    pub color: Color,
}

static CACHE: Mutex<Option<(u64, BallStyle)>> = Mutex::new(None);

fn read_style() -> BallStyle {
    BallStyle {
        mode: BallMode::read(),
        color: parse_hex(&color_hex()).unwrap_or(Color::new(1., 1., 1., 1.)),
    }
}

/// Cached ball style; refreshed whenever a ball setting changes.
pub fn style() -> BallStyle {
    let revision = local_storage::match_image_revision();
    let Ok(mut cache) = CACHE.lock() else {
        return read_style();
    };
    match *cache {
        Some((cached, style)) if cached == revision => style,
        _ => {
            let style = read_style();
            *cache = Some((revision, style));
            style
        }
    }
}

/// `#rgb`, `#rrggbb` or the same without `#` (any case) -> opaque colour.
pub fn parse_hex(value: &str) -> Option<Color> {
    let (r, g, b) = parse_rgb(value)?;
    Some(Color::from_rgba(r, g, b, 255))
}

fn parse_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let digits = value.trim().trim_start_matches('#');
    if !digits.is_ascii() {
        return None;
    }
    let rgb = match digits.len() {
        3 => {
            let v = u32::from_str_radix(digits, 16).ok()?;
            let expand = |n: u32| ((n & 0xf) * 0x11) as u8;
            return Some((expand(v >> 8), expand(v >> 4), expand(v)));
        }
        6 => u32::from_str_radix(digits, 16).ok()?,
        _ => return None,
    };
    Some(((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

/// Normalises any accepted spelling to `#rrggbb`.
pub fn normalize_hex(value: &str) -> Option<String> {
    let (r, g, b) = parse_rgb(value)?;
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

pub fn color() -> Color {
    style().color
}

pub fn color_hex() -> String {
    local_storage::get("pandaBallColor")
        .and_then(|hex| normalize_hex(&hex))
        .unwrap_or_else(|| DEFAULT_HEX.into())
}

pub fn set_color(hex: String) {
    if let Some(hex) = normalize_hex(&hex) {
        local_storage::edit(|edit| edit.set("pandaBallColor", hex));
    }
}

/// Quick colours offered when the system has no colour dialog.
pub const PRESETS: [(&str, &str); 12] = [
    ("Blanco", "#ffffff"),
    ("Negro", "#000000"),
    ("Rojo", "#e63946"),
    ("Naranja", "#ff8c1a"),
    ("Amarillo", "#ffd60a"),
    ("Verde", "#2dc653"),
    ("Celeste", "#4cc9f0"),
    ("Azul", "#3a6ff7"),
    ("Violeta", "#8e44ff"),
    ("Rosa", "#ff5fa2"),
    ("Dorado", "#d4af37"),
    ("Gris", "#9aa0a6"),
];

pub fn set_preset(index: usize) {
    if let Some((_, hex)) = PRESETS.get(index) {
        set_color((*hex).into());
        BallMode::Color.save();
    }
}

#[derive(Debug)]
pub enum PickOutcome {
    Picked(String),
    Cancelled,
}

static PICK: Mutex<Option<Receiver<PickOutcome>>> = Mutex::new(None);

/// True when a native colour dialog can be shown on this system.
pub fn native_picker_available() -> bool {
    crate::platform::color_dialog_available()
}

/// Opens the system colour dialog on a worker thread so the game loop (and a hosted
/// room) never freezes while it is open. Returns false if one is already open.
pub fn request_pick() -> bool {
    let Ok(mut slot) = PICK.lock() else {
        return false;
    };
    if slot.is_some() {
        return false;
    }
    let seed = color_hex();
    let (sender, receiver) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("ball-color-dialog".into())
        .spawn(move || {
            let outcome = match crate::platform::pick_color(&seed) {
                Some(hex) => PickOutcome::Picked(hex),
                None => PickOutcome::Cancelled,
            };
            let _ = sender.send(outcome);
        })
        .is_ok();
    if spawned {
        *slot = Some(receiver);
    }
    spawned
}

/// Result of the colour dialog, once the user closed it.
pub fn poll_pick() -> Option<PickOutcome> {
    let mut slot = PICK.try_lock().ok()?;
    let receiver = slot.as_ref()?;
    match receiver.try_recv() {
        Ok(outcome) => {
            *slot = None;
            Some(outcome)
        }
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => {
            *slot = None;
            Some(PickOutcome::Cancelled)
        }
    }
}
