use base64::Engine;
use image::Rgba;
use macroquad::prelude::*;
use sha1::{Digest, Sha1};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{OnceLock, RwLock};

use super::image_fit::ImageFit;

fn mime(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Some("image/png"),
        Some("jpg") | Some("jpeg") => Some("image/jpeg"),
        Some("webp") => Some("image/webp"),
        Some("gif") => Some("image/gif"),
        _ => None,
    }
}

pub fn read_data_uri(path: &Path) -> Option<String> {
    let mime = mime(path)?;
    let bytes = std::fs::read(path).ok()?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

pub fn decode_data_uri(uri: &str) -> Option<(String, Vec<u8>)> {
    let (header, payload) = uri.split_once(',')?;
    let mime = header.strip_prefix("data:")?.strip_suffix(";base64")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .ok()?;
    Some((mime.to_string(), bytes))
}

pub fn texture(uri: &str) -> Option<Texture2D> {
    static CACHE: OnceLock<RwLock<Option<(String, Texture2D)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| RwLock::new(None));
    if let Ok(guard) = cache.read() {
        if let Some((key, texture)) = guard.as_ref() {
            if key == uri {
                return Some(texture.clone());
            }
        }
    }
    let (_, bytes) = decode_data_uri(uri)?;
    let image = image::load_from_memory(&bytes).ok()?;
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    let texture = Texture2D::from_rgba8(width as u16, height as u16, &rgba);
    if let Ok(mut guard) = cache.write() {
        *guard = Some((uri.to_string(), texture.clone()));
    }
    Some(texture)
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum FitTextureMode {

    BallDisc,

    AvatarDisc,

    EditorPreview {
        width: u32,
        height: u32,
        radius: u32,
    },
}

const FIT_CACHE_LIMIT: usize = 12;
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct FitKey {
    image: [u8; 20],
    mode: FitTextureMode,
    transform: [u64; 3],
}
struct FitCache {
    textures: HashMap<FitKey, Texture2D>,
    order: VecDeque<FitKey>,
}

static FIT_CACHE: OnceLock<RwLock<FitCache>> = OnceLock::new();

pub fn release_match_textures() {
    if let Some(cache) = FIT_CACHE.get() {
        if let Ok(mut c) = cache.write() {
            c.textures
                .retain(|k, _| matches!(k.mode, FitTextureMode::EditorPreview { .. }));
            c.order
                .retain(|k| matches!(k.mode, FitTextureMode::EditorPreview { .. }));
        }
    }
}

pub fn fit_texture(uri: &str, fit: ImageFit, mode: FitTextureMode) -> Option<Texture2D> {
    let key = FitKey {
        image: Sha1::digest(uri.as_bytes()).into(),
        mode,
        transform: [
            fit.zoom.to_bits(),
            fit.offset_x.to_bits(),
            fit.offset_y.to_bits(),
        ],
    };
    let cache = FIT_CACHE.get_or_init(|| {
        RwLock::new(FitCache {
            textures: HashMap::new(),
            order: VecDeque::new(),
        })
    });
    if let Ok(guard) = cache.read() {
        if let Some(texture) = guard.textures.get(&key) {
            return Some(texture.clone());
        }
    }

    let (_, bytes) = decode_data_uri(uri)?;
    let source = image::load_from_memory(&bytes).ok()?.into_rgba8();
    let (image_width, image_height) = source.dimensions();
    if image_width == 0 || image_height == 0 {
        return None;
    }
    let fitted = match mode {
        FitTextureMode::BallDisc => rasterise_ball_disc(&source, fit),
        FitTextureMode::AvatarDisc => rasterise_avatar_disc(&source, fit),
        FitTextureMode::EditorPreview {
            width,
            height,
            radius,
        } => rasterise_editor_preview(&source, fit, width, height, radius),
    };
    let (width, height) = fitted.dimensions();
    let texture = Texture2D::from_rgba8(width as u16, height as u16, fitted.as_raw());
    if let Ok(mut guard) = cache.write() {
        if let Some(position) = guard.order.iter().position(|old| old == &key) {
            guard.order.remove(position);
        }
        if matches!(key.mode, FitTextureMode::EditorPreview { .. }) {
            guard
                .order
                .retain(|k| !matches!(k.mode, FitTextureMode::EditorPreview { .. }));
            guard
                .textures
                .retain(|k, _| !matches!(k.mode, FitTextureMode::EditorPreview { .. }));
        }
        guard.textures.insert(key, texture.clone());
        guard.order.push_back(key);
        while guard.order.len() > FIT_CACHE_LIMIT {
            if let Some(old) = guard.order.pop_front() {
                guard.textures.remove(&old);
            }
        }
    }
    Some(texture)
}

pub(crate) fn fitted_rgba(
    uri: &str,
    fit: ImageFit,
    mode: FitTextureMode,
) -> Option<image::RgbaImage> {
    if uri.len() > 24 * 1024 * 1024 {
        return None;
    }
    let (_, bytes) = decode_data_uri(uri)?;
    let mut reader = image::io::Reader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::io::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);

    limits.max_alloc = Some(24 * 1024 * 1024);
    reader.limits(limits);
    let source = reader.decode().ok()?.into_rgba8();
    if source.width() == 0 || source.height() == 0 {
        return None;
    }
    Some(match mode {
        FitTextureMode::BallDisc => rasterise_ball_disc(&source, fit),
        FitTextureMode::AvatarDisc => rasterise_avatar_disc(&source, fit),
        FitTextureMode::EditorPreview { width, height, radius } => {
            rasterise_editor_preview(&source, fit, width, height, radius)
        }
    })
}

const FIT_DISC_SIZE: u32 = 128;

pub fn saved_ball() -> Option<Texture2D> {
    use super::{image_fit::ImageKind, local_storage};
    thread_local! {static BALL:std::cell::RefCell<Option<(u64,Option<Texture2D>)>>=const{std::cell::RefCell::new(None)};}
    let revision = local_storage::match_image_revision();
    BALL.with(|slot| {
        let mut slot = slot.borrow_mut();
        if let Some((r, tex)) = slot.as_ref() {
            if *r == revision {
                return tex.clone();
            }
        }
        let fit = ImageFit::load(ImageKind::Ball);
        let tex = local_storage::with_value("pandaBallTexture", |v| {
            v.and_then(|uri| fit_texture(uri, fit, FitTextureMode::BallDisc))
        });
        *slot = Some((revision, tex.clone()));
        tex
    })
}

fn rasterise_ball_disc(source: &image::RgbaImage, fit: ImageFit) -> image::RgbaImage {
    let mut output = image::RgbaImage::new(FIT_DISC_SIZE, FIT_DISC_SIZE);
    let rect = fit.ball_bake(source.width(), source.height());
    if rect.size <= 0.0 || fit.zoom <= 0.0 {
        return output;
    }
    let feather = 2.0 / FIT_DISC_SIZE as f32;
    for y in 0..FIT_DISC_SIZE {
        for x in 0..FIT_DISC_SIZE {
            let nx = (x as f32 + 0.5) / FIT_DISC_SIZE as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / FIT_DISC_SIZE as f32 * 2.0 - 1.0;
            let alpha = circle_alpha((nx * nx + ny * ny).sqrt(), 1.0, feather);
            if alpha <= 0.0 {
                continue;
            }
            let sx = rect.x + (nx as f64 + 1.0) * 0.5 * rect.size;
            let sy = rect.y + (ny as f64 + 1.0) * 0.5 * rect.size;
            let pixel = sample_pixel(source, sx, sy);
            output.put_pixel(x, y, with_alpha(pixel, alpha));
        }
    }
    output
}

fn rasterise_avatar_disc(source: &image::RgbaImage, fit: ImageFit) -> image::RgbaImage {
    let mut output = image::RgbaImage::new(FIT_DISC_SIZE, FIT_DISC_SIZE);
    let rect = fit.center_crop(source.width(), source.height());
    if rect.size <= 0.0 || fit.zoom <= 0.0 {
        return output;
    }
    let feather = 2.0 / FIT_DISC_SIZE as f32;
    for y in 0..FIT_DISC_SIZE {
        for x in 0..FIT_DISC_SIZE {
            let nx = (x as f32 + 0.5) / FIT_DISC_SIZE as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / FIT_DISC_SIZE as f32 * 2.0 - 1.0;
            let alpha = circle_alpha((nx * nx + ny * ny).sqrt(), 1.0, feather);
            if alpha <= 0.0 {
                continue;
            }

            let sx = rect.x + rect.size * 0.5 * (1.0 + (nx as f64 - fit.offset_x) / fit.zoom);
            let sy = rect.y + rect.size * 0.5 * (1.0 + (ny as f64 - fit.offset_y) / fit.zoom);
            let pixel = sample_pixel(source, sx, sy);
            output.put_pixel(x, y, with_alpha(pixel, alpha));
        }
    }
    output
}

pub(crate) fn rasterise_editor_preview(
    source: &image::RgbaImage,
    fit: ImageFit,
    width: u32,
    height: u32,
    radius: u32,
) -> image::RgbaImage {
    let mut output = image::RgbaImage::new(width, height);
    let rect = fit.center_crop(source.width(), source.height());
    let radius = radius as f32;
    let draw_radius = radius * fit.zoom as f32;
    if rect.size <= 0.0 || draw_radius <= 0.0 {
        return output;
    }
    let center_x = width as f32 * 0.5;
    let center_y = height as f32 * 0.5;
    let image_cx = center_x + fit.offset_x as f32 * radius;
    let image_cy = center_y + fit.offset_y as f32 * radius;
    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let alpha = circle_alpha((px - center_x).hypot(py - center_y), radius, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let sx =
                rect.x + ((px - (image_cx - draw_radius)) / (2.0 * draw_radius)) as f64 * rect.size;
            let sy =
                rect.y + ((py - (image_cy - draw_radius)) / (2.0 * draw_radius)) as f64 * rect.size;
            let pixel = sample_pixel(source, sx, sy);
            output.put_pixel(x, y, with_alpha(pixel, alpha));
        }
    }
    output
}

fn sample_pixel(source: &image::RgbaImage, x: f64, y: f64) -> Rgba<u8> {
    if x < 0.0 || y < 0.0 || x >= source.width() as f64 || y >= source.height() as f64 {
        return Rgba([0, 0, 0, 0]);
    }
    *source.get_pixel(x as u32, y as u32)
}

fn with_alpha(pixel: Rgba<u8>, multiplier: f32) -> Rgba<u8> {
    Rgba([
        pixel[0],
        pixel[1],
        pixel[2],
        (pixel[3] as f32 * multiplier).clamp(0.0, 255.0) as u8,
    ])
}

fn circle_alpha(distance: f32, radius: f32, feather: f32) -> f32 {
    if distance >= radius {
        0.0
    } else if feather <= 0.0 || distance <= radius - feather {
        1.0
    } else {
        (radius - distance) / feather
    }
}

