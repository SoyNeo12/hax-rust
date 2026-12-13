use macroquad::prelude::*;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex, OnceLock,
};

use crate::ui::paint::rasterize_svg;

use super::field_presets::FIELD_PRESETS;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Source {
    #[default]
    Stadium,
    Preset(usize),
    Custom,
}

#[derive(Default)]
struct Selection {
    source: Source,
    uri: Option<String>,

    texture: Option<Option<Texture2D>>,
}
static ACTIVE: OnceLock<Mutex<Selection>> = OnceLock::new();
static THUMBS: OnceLock<Vec<OnceLock<Option<Texture2D>>>> = OnceLock::new();
static REVISION: AtomicU64 = AtomicU64::new(0);

fn active_lock() -> std::sync::MutexGuard<'static, Selection> {
    ACTIVE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn path() -> std::path::PathBuf {
    crate::ui::theme::config_dir().join("field-bg")
}

pub fn source() -> Source {
    active_lock().source
}

pub(crate) fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

pub(crate) fn active_data_uri() -> Option<String> {
    active_lock().uri.clone()
}

fn selection(uri: Option<String>) -> Selection {
    let source = match uri.as_deref() {
        None => Source::Stadium,
        Some(value) => FIELD_PRESETS
            .iter()
            .position(|(_, _, s)| *s == value)
            .map_or(Source::Custom, Source::Preset),
    };
    Selection {
        source,
        uri,
        texture: None,
    }
}

pub fn active_texture() -> Option<Texture2D> {
    let mut sel = active_lock();
    if let Some(tex) = &sel.texture {
        return tex.clone();
    }
    let tex = decode(sel.uri.as_deref()?, false);
    sel.texture = Some(tex.clone());
    tex
}

pub fn load_saved() {
    let value = super::local_storage::get("pandaFieldBg")
        .or_else(|| std::fs::read_to_string(path()).ok())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    *active_lock() = selection(value);
    REVISION.fetch_add(1, Ordering::Relaxed);
}

pub fn select(index: Option<usize>) {
    set(index
        .and_then(|i| FIELD_PRESETS.get(i))
        .map(|(_, _, src)| (*src).to_owned()));
}

pub fn set(value: Option<String>) {
    let selected = selection(value);
    super::local_storage::edit(|e| {
        if let Some(uri) = selected.uri.as_ref() {
            e.set("pandaFieldBg", uri.as_str());
        } else {
            e.remove("pandaFieldBg");
        }
        if let Source::Preset(i) = selected.source {
            e.set("pandaFieldBgPreset", FIELD_PRESETS[i].0);
        } else {
            e.remove("pandaFieldBgPreset");
        }
    });
    match &selected.uri {
        Some(uri) => {
            let _ = std::fs::write(path(), uri);
        }
        None => {
            let _ = std::fs::remove_file(path());
        }
    }
    *active_lock() = selected;
    REVISION.fetch_add(1, Ordering::Relaxed);
}

fn percent_decode(value: &str) -> Vec<u8> {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2])) {
                out.push(hi * 16 + lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn decode(uri: &str, thumbnail: bool) -> Option<Texture2D> {
    if let Some(encoded) = uri.strip_prefix("data:image/svg+xml;charset=utf-8,") {
        let svg = percent_decode(encoded);
        return Some(rasterize_svg(std::str::from_utf8(&svg).ok()?));
    }

    let (_, bytes) = super::image_data::decode_data_uri(uri)?;
    let image = image::load_from_memory(&bytes).ok()?;
    let rgba = if thumbnail {
        image.thumbnail(160, 120)
    } else if image.width().max(image.height()) > 2048 {
        image.thumbnail(2048, 2048)
    } else {
        image
    }
    .into_rgba8();
    let (width, height) = rgba.dimensions();
    let texture = Texture2D::from_rgba8(width as u16, height as u16, &rgba);
    texture.set_filter(FilterMode::Linear);
    Some(texture)
}

pub fn thumbnail(index: usize) -> Option<&'static Texture2D> {
    let thumbs = THUMBS.get_or_init(|| (0..FIELD_PRESETS.len()).map(|_| OnceLock::new()).collect());
    let cell = thumbs.get(index)?;
    cell.get_or_init(|| decode(FIELD_PRESETS[index].2, true))
        .as_ref()
}

